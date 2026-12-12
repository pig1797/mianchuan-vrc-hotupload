use crate::typetree::{
    read_typetree, read_typetree_root_filtered, write_typetree, BinReader, BinWriter, Endian,
    TtValue, TypeTreeNode,
};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct SerializedType {
    pub class_id: i32,
    pub is_stripped_type: bool,
    pub script_type_index: i16,
    pub script_id: Option<[u8; 16]>,
    pub old_type_hash: Option<[u8; 16]>,
    pub node: Option<TypeTreeNode>,
    pub class_name: Option<String>,
    pub namespace: Option<String>,
    pub assembly_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ObjectInfo {
    pub path_id: i64,
    pub byte_start: usize,
    pub byte_size: usize,
    pub type_id: usize,
    pub raw_type_id: i32,
    pub class_id: i32,
    pub legacy_class_id: u16,
    pub legacy_is_destroyed: u16,
    pub legacy_script_type_index: i16,
    pub legacy_stripped: u8,
}

#[derive(Debug, Clone)]
pub struct SerializedAssetFile {
    pub node_index: usize,
    pub name: String,
    pub format_version: u32,
    pub data_offset: usize,
    pub endian: Endian,
    pub unity_version: String,
    pub target_platform: i32,
    pub enable_type_tree: bool,
    pub big_id_enabled: bool,
    pub types: Vec<SerializedType>,
    pub ref_types: Vec<SerializedType>,
    pub objects: HashMap<i64, ObjectInfo>,
    pub object_order: Vec<i64>,
    pub raw_bytes: Vec<u8>,
    header_end_pos: usize,
    after_platform_pos: usize,
    objects_count_pos: usize,
    objects_end_pos: usize,
    metadata_end_pos: usize,
}

impl SerializedAssetFile {
    pub fn parse(node_index: usize, name: String, raw_bytes: Vec<u8>) -> Result<Self, String> {
        if raw_bytes.len() < 20 {
            return Err(format!("SerializedFile {} 过短", name));
        }
        let mut hr = BinReader::new(&raw_bytes, Endian::Big, 0);
        let mut metadata_size = hr.read_u32()? as usize;
        let mut file_size = hr.read_u32()? as u64;
        let format_version = hr.read_u32()?;
        let mut data_offset = hr.read_u32()? as usize;

        let endian = if format_version >= 9 {
            let big = hr.read_u8()? != 0;
            let _reserved = hr.read_slice(3)?;
            if format_version >= 22 {
                metadata_size = hr.read_u32()? as usize;
                file_size = hr.read_u64()?;
                data_offset = hr.read_u64()? as usize;
                let _unknown = hr.read_i64()?;
            }
            if big {
                Endian::Big
            } else {
                Endian::Little
            }
        } else {
            return Err(format!("不支持过旧的 SerializedFile 版本: {format_version}"));
        };

        if file_size as usize > raw_bytes.len() || data_offset > raw_bytes.len() {
            return Err(format!(
                "SerializedFile {} 声明大小越界 (file_size={file_size}, actual={})",
                name,
                raw_bytes.len()
            ));
        }

        let header_end_pos = hr.pos;
        let metadata_end_pos = header_end_pos
            .checked_add(metadata_size)
            .ok_or("metadata_size 溢出")?;
        if metadata_end_pos > raw_bytes.len() {
            return Err(format!(
                "SerializedFile {} 元数据区间越界 ({metadata_end_pos} > {})",
                name,
                raw_bytes.len()
            ));
        }

        let mut r = BinReader::new(&raw_bytes[header_end_pos..], endian, header_end_pos & 3);
        let unity_version = if format_version >= 7 {
            r.read_cstring()?
        } else {
            String::new()
        };
        let target_platform = if format_version >= 8 {
            r.read_i32()?
        } else {
            0
        };
        let after_platform_pos = header_end_pos + r.pos;

        let enable_type_tree = if format_version >= 13 {
            r.read_u8()? != 0
        } else {
            true
        };

        let type_count = r.read_i32()?;
        if !(0..=100_000).contains(&type_count) {
            return Err(format!("异常 SerializedType 数量: {type_count}"));
        }
        let mut types = Vec::with_capacity(type_count as usize);
        for _ in 0..type_count {
            types.push(parse_serialized_type(
                &mut r,
                format_version,
                enable_type_tree,
                false,
            )?);
        }

        let big_id_enabled = if (7..14).contains(&format_version) {
            r.read_i32()? != 0
        } else {
            false
        };

        let objects_count_pos = header_end_pos + r.pos;
        let object_count = r.read_i32()?;
        if !(0..=1_000_000).contains(&object_count) {
            return Err(format!("异常 ObjectInfo 数量: {object_count}"));
        }
        let mut objects = HashMap::with_capacity(object_count as usize);
        let mut object_order = Vec::with_capacity(object_count as usize);
        for _ in 0..object_count {
            let path_id = if big_id_enabled {
                r.read_i64()?
            } else if format_version < 14 {
                r.read_i32()? as i64
            } else {
                r.align(4)?;
                r.read_i64()?
            };

            let rel_start = if format_version >= 22 {
                r.read_i64()? as usize
            } else {
                r.read_u32()? as usize
            };
            let byte_start = data_offset
                .checked_add(rel_start)
                .ok_or("ObjectInfo byte_start 溢出")?;
            let byte_size = r.read_u32()? as usize;
            if byte_start.saturating_add(byte_size) > raw_bytes.len() {
                return Err(format!(
                    "Object (path_id={path_id}) 数据范围越界 ({byte_start} + {byte_size} > {})",
                    raw_bytes.len()
                ));
            }

            let raw_type_id = r.read_i32()?;
            let mut legacy_class_id = 0u16;
            let (type_id, class_id) = if format_version < 16 {
                legacy_class_id = r.read_u16()?;
                let tid = types
                    .iter()
                    .position(|t| t.class_id == raw_type_id)
                    .ok_or("未找到旧版 SerializedType")?;
                (tid, legacy_class_id as i32)
            } else {
                let tid = usize::try_from(raw_type_id).map_err(|_| "负数 type_id")?;
                let typ = types.get(tid).ok_or("ObjectInfo type_id 越界")?;
                (tid, typ.class_id)
            };

            let legacy_is_destroyed = if format_version < 11 {
                r.read_u16()?
            } else {
                0
            };
            let legacy_script_type_index = if (11..17).contains(&format_version) {
                r.read_i16()?
            } else {
                0
            };
            let legacy_stripped = if format_version == 15 || format_version == 16 {
                r.read_u8()?
            } else {
                0
            };

            object_order.push(path_id);
            objects.insert(
                path_id,
                ObjectInfo {
                    path_id,
                    byte_start,
                    byte_size,
                    type_id,
                    raw_type_id,
                    class_id,
                    legacy_class_id,
                    legacy_is_destroyed,
                    legacy_script_type_index,
                    legacy_stripped,
                },
            );
        }
        let objects_end_pos = header_end_pos + r.pos;

        if format_version >= 11 {
            let script_count = r.read_i32()?;
            if !(0..=100_000).contains(&script_count) {
                return Err("异常 ScriptTypes 数量".to_string());
            }
            for _ in 0..script_count {
                let _file_idx = r.read_i32()?;
                if format_version < 14 {
                    let _id = r.read_i32()?;
                } else {
                    r.align(4)?;
                    let _id = r.read_i64()?;
                }
            }
        }

        let ext_count = r.read_i32()?;
        if !(0..=100_000).contains(&ext_count) {
            return Err("异常 Externals 数量".to_string());
        }
        for _ in 0..ext_count {
            if format_version >= 6 {
                let _tmp = r.read_cstring()?;
            }
            if format_version >= 5 {
                let _guid = r.read_slice(16)?;
                let _typ = r.read_i32()?;
            }
            let _path = r.read_cstring()?;
        }

        let mut ref_types = Vec::new();
        if format_version >= 20 {
            let ref_count = r.read_i32()?;
            if !(0..=100_000).contains(&ref_count) {
                return Err("异常 RefTypes 数量".to_string());
            }
            for _ in 0..ref_count {
                ref_types.push(parse_serialized_type(
                    &mut r,
                    format_version,
                    enable_type_tree,
                    true,
                )?);
            }
        }

        Ok(Self {
            node_index,
            name,
            format_version,
            data_offset,
            endian,
            unity_version,
            target_platform,
            enable_type_tree,
            big_id_enabled,
            types,
            ref_types,
            objects,
            object_order,
            raw_bytes,
            header_end_pos,
            after_platform_pos,
            objects_count_pos,
            objects_end_pos,
            metadata_end_pos,
        })
    }

    #[inline]
    pub fn object_bytes(&self, info: &ObjectInfo) -> &[u8] {
        &self.raw_bytes[info.byte_start..info.byte_start + info.byte_size]
    }

    pub fn type_tree_for(&self, info: &ObjectInfo) -> Option<&TypeTreeNode> {
        self.types.get(info.type_id).and_then(|t| t.node.as_ref())
    }

    pub fn read_object_filtered(
        &self,
        info: &ObjectInfo,
        wanted_root_fields: &[&str],
    ) -> Result<TtValue, String> {
        let tree = self
            .type_tree_for(info)
            .ok_or_else(|| format!("对象 path_id={} 缺少 TypeTree", info.path_id))?;
        let phase = info.byte_start & 3;
        read_typetree_root_filtered(
            tree,
            self.object_bytes(info),
            self.endian,
            phase,
            &self.ref_types,
            wanted_root_fields,
        )
    }

    pub fn read_object(&self, info: &ObjectInfo) -> Result<TtValue, String> {
        let tree = self
            .type_tree_for(info)
            .ok_or_else(|| format!("对象 path_id={} 缺少 TypeTree", info.path_id))?;
        let phase = info.byte_start & 3;
        read_typetree(
            tree,
            self.object_bytes(info),
            self.endian,
            phase,
            &self.ref_types,
            true,
        )
    }

    pub fn serialize_object(&self, info: &ObjectInfo, val: &TtValue) -> Result<Vec<u8>, String> {
        let tree = self
            .type_tree_for(info)
            .ok_or_else(|| format!("对象 path_id={} 缺少 TypeTree", info.path_id))?;
        write_typetree(
            val,
            tree,
            self.endian,
            0,
            &self.ref_types,
            info.byte_size.saturating_add(64),
        )
    }

    pub fn assets_of_class(&self, class_id: i32) -> Vec<&ObjectInfo> {
        self.object_order
            .iter()
            .filter_map(|pid| self.objects.get(pid))
            .filter(|o| o.class_id == class_id)
            .collect()
    }

    pub fn rebuild_bytes(
        &self,
        replacements: &HashMap<i64, Vec<u8>>,
        new_unity_version: Option<&str>,
        new_target_platform: Option<i32>,
    ) -> Result<Vec<u8>, String> {
        let header_size = if self.format_version >= 22 { 48usize } else { 20usize };
        let mut obj_rel_starts: HashMap<i64, usize> = HashMap::with_capacity(self.object_order.len());
        let mut obj_sizes: HashMap<i64, usize> = HashMap::with_capacity(self.object_order.len());

        let mut data_block = Vec::with_capacity(self.raw_bytes.len().saturating_sub(self.data_offset) + 4096);
        for &pid in &self.object_order {
            let info = self.objects.get(&pid).ok_or("object_order 与 objects 不一致")?;
            let payload = match replacements.get(&pid) {
                Some(custom) => custom.as_slice(),
                None => self.object_bytes(info),
            };
            while (data_block.len() & 7) != 0 {
                data_block.push(0);
            }
            obj_rel_starts.insert(pid, data_block.len());
            obj_sizes.insert(pid, payload.len());
            data_block.extend_from_slice(payload);
        }

        let mut meta = BinWriter::new(
            self.endian,
            header_size & 3,
            self.metadata_end_pos.saturating_sub(self.header_end_pos) + 128,
        );
        if self.format_version >= 7 {
            let ver = new_unity_version.unwrap_or(&self.unity_version);
            meta.buf.extend_from_slice(ver.as_bytes());
            meta.buf.push(0);
        }
        if self.format_version >= 8 {
            let plat = new_target_platform.unwrap_or(self.target_platform);
            meta.write_i32(plat);
        }
        meta.buf
            .extend_from_slice(&self.raw_bytes[self.after_platform_pos..self.objects_count_pos]);

        meta.write_i32(self.object_order.len() as i32);
        for &pid in &self.object_order {
            let info = &self.objects[&pid];
            let rel_start = obj_rel_starts[&pid];
            let byte_size = obj_sizes[&pid];
            if self.big_id_enabled {
                meta.write_i64(pid);
            } else if self.format_version < 14 {
                meta.write_i32(pid as i32);
            } else {
                meta.align(4);
                meta.write_i64(pid);
            }
            if self.format_version >= 22 {
                meta.write_i64(rel_start as i64);
            } else {
                meta.write_u32(rel_start as u32);
            }
            meta.write_u32(byte_size as u32);
            meta.write_i32(info.raw_type_id);
            if self.format_version < 16 {
                meta.write_u16(info.legacy_class_id);
            }
            if self.format_version < 11 {
                meta.write_u16(info.legacy_is_destroyed);
            }
            if (11..17).contains(&self.format_version) {
                meta.write_i16(info.legacy_script_type_index);
            }
            if self.format_version == 15 || self.format_version == 16 {
                meta.write_u8(info.legacy_stripped);
            }
        }

        let orig_tail_phase = self.objects_end_pos & 3;
        let new_tail_phase = (header_size + meta.buf.len()) & 3;
        if orig_tail_phase != new_tail_phase && self.format_version >= 11 {
            self.rewrite_post_objects_metadata(&mut meta)?;
        } else {
            meta.buf
                .extend_from_slice(&self.raw_bytes[self.objects_end_pos..self.metadata_end_pos]);
        }

        let metadata_size = meta.buf.len();
        let mut new_data_offset = (header_size + metadata_size + 15) & !15;
        if self.data_offset >= 0x1000 && new_data_offset < 0x1000 {
            new_data_offset = 0x1000;
        }
        let total_file_size = new_data_offset + data_block.len();

        let mut out = Vec::with_capacity(total_file_size);
        let big_endian_byte: u8 = if self.endian == Endian::Big { 1 } else { 0 };
        if self.format_version >= 22 {
            out.extend_from_slice(&0u32.to_be_bytes());
            out.extend_from_slice(&0u32.to_be_bytes());
            out.extend_from_slice(&self.format_version.to_be_bytes());
            out.extend_from_slice(&0u32.to_be_bytes());
            out.push(big_endian_byte);
            out.extend_from_slice(&[0u8; 3]);
            out.extend_from_slice(&(metadata_size as u32).to_be_bytes());
            out.extend_from_slice(&(total_file_size as u64).to_be_bytes());
            out.extend_from_slice(&(new_data_offset as u64).to_be_bytes());
            out.extend_from_slice(&0i64.to_be_bytes());
        } else {
            out.extend_from_slice(&(metadata_size as u32).to_be_bytes());
            out.extend_from_slice(&(total_file_size as u32).to_be_bytes());
            out.extend_from_slice(&self.format_version.to_be_bytes());
            out.extend_from_slice(&(new_data_offset as u32).to_be_bytes());
            out.push(big_endian_byte);
            out.extend_from_slice(&[0u8; 3]);
        }
        out.extend_from_slice(&meta.buf);
        if out.len() < new_data_offset {
            out.resize(new_data_offset, 0);
        }
        out.extend_from_slice(&data_block);
        Ok(out)
    }

    fn rewrite_post_objects_metadata(&self, meta: &mut BinWriter) -> Result<(), String> {
        let mut r = BinReader::new(
            &self.raw_bytes[self.objects_end_pos..self.metadata_end_pos],
            self.endian,
            self.objects_end_pos & 3,
        );
        if self.format_version >= 11 {
            let script_count = r.read_i32()?;
            meta.write_i32(script_count);
            for _ in 0..script_count {
                let file_idx = r.read_i32()?;
                meta.write_i32(file_idx);
                if self.format_version < 14 {
                    let id = r.read_i32()?;
                    meta.write_i32(id);
                } else {
                    r.align(4)?;
                    meta.align(4);
                    let id = r.read_i64()?;
                    meta.write_i64(id);
                }
            }
        }
        meta.buf.extend_from_slice(&r.data[r.pos..]);
        Ok(())
    }
}

fn parse_serialized_type(
    r: &mut BinReader,
    format_version: u32,
    enable_type_tree: bool,
    is_ref_type: bool,
) -> Result<SerializedType, String> {
    let class_id = r.read_i32()?;
    let is_stripped_type = if format_version >= 16 {
        r.read_u8()? != 0
    } else {
        false
    };
    let script_type_index = if format_version >= 17 {
        r.read_i16()?
    } else {
        -1
    };

    let mut script_id = None;
    let mut old_type_hash = None;
    if format_version >= 13 {
        let has_script_id = if is_ref_type {
            script_type_index >= 0
        } else {
            (format_version < 16 && class_id < 0) || (format_version >= 16 && class_id == 114)
        };
        if has_script_id {
            let s = r.read_slice(16)?;
            let mut arr = [0u8; 16];
            arr.copy_from_slice(s);
            script_id = Some(arr);
        }
        let h = r.read_slice(16)?;
        let mut arr = [0u8; 16];
        arr.copy_from_slice(h);
        old_type_hash = Some(arr);
    }

    let mut node = None;
    let mut class_name = None;
    let mut namespace = None;
    let mut assembly_name = None;

    if enable_type_tree {
        if format_version >= 12 || format_version == 10 {
            node = Some(TypeTreeNode::parse_blob(r, format_version)?);
        } else {
            node = Some(TypeTreeNode::parse_legacy(r, format_version)?);
        }
        if format_version >= 21 {
            if is_ref_type {
                class_name = Some(r.read_cstring()?);
                namespace = Some(r.read_cstring()?);
                assembly_name = Some(r.read_cstring()?);
            } else {
                let dep_count = r.read_i32()?;
                if !(0..=100_000).contains(&dep_count) {
                    return Err(format!("异常 type_dependencies 数量: {dep_count}"));
                }
                let _ = r.read_slice((dep_count as usize) * 4)?;
            }
        }
    }

    Ok(SerializedType {
        class_id,
        is_stripped_type,
        script_type_index,
        script_id,
        old_type_hash,
        node,
        class_name,
        namespace,
        assembly_name,
    })
}
