use crate::serialized_file::SerializedType;

pub const K_ALIGN_BYTES: i32 = 0x4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endian {
    Little,
    Big,
}

pub struct BinReader<'a> {
    pub data: &'a [u8],
    pub pos: usize,
    pub phase: usize,
    pub endian: Endian,
}

impl<'a> BinReader<'a> {
    pub fn new(data: &'a [u8], endian: Endian, phase: usize) -> Self {
        Self {
            data,
            pos: 0,
            phase: phase & 3,
            endian,
        }
    }

    #[inline]
    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    #[inline]
    pub fn read_slice(&mut self, len: usize) -> Result<&'a [u8], String> {
        if len > self.remaining() {
            return Err(format!(
                "二进制读取越界: 位置 {} 请求 {} 字节，剩余 {}",
                self.pos,
                len,
                self.remaining()
            ));
        }
        let s = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(s)
    }

    #[inline]
    pub fn align(&mut self, alignment: usize) -> Result<(), String> {
        let m = (self.pos + self.phase) % alignment;
        if m != 0 {
            let pad = alignment - m;
            if pad > self.remaining() {
                return Err("对齐填充超出对象末尾".to_string());
            }
            self.pos += pad;
        }
        Ok(())
    }

    #[inline]
    pub fn read_u8(&mut self) -> Result<u8, String> {
        Ok(self.read_slice(1)?[0])
    }

    #[inline]
    pub fn read_i8(&mut self) -> Result<i8, String> {
        Ok(self.read_u8()? as i8)
    }

    #[inline]
    pub fn read_u16(&mut self) -> Result<u16, String> {
        let b: [u8; 2] = self.read_slice(2)?.try_into().unwrap();
        Ok(match self.endian {
            Endian::Little => u16::from_le_bytes(b),
            Endian::Big => u16::from_be_bytes(b),
        })
    }

    #[inline]
    pub fn read_i16(&mut self) -> Result<i16, String> {
        Ok(self.read_u16()? as i16)
    }

    #[inline]
    pub fn read_u32(&mut self) -> Result<u32, String> {
        let b: [u8; 4] = self.read_slice(4)?.try_into().unwrap();
        Ok(match self.endian {
            Endian::Little => u32::from_le_bytes(b),
            Endian::Big => u32::from_be_bytes(b),
        })
    }

    #[inline]
    pub fn read_i32(&mut self) -> Result<i32, String> {
        Ok(self.read_u32()? as i32)
    }

    #[inline]
    pub fn read_u64(&mut self) -> Result<u64, String> {
        let b: [u8; 8] = self.read_slice(8)?.try_into().unwrap();
        Ok(match self.endian {
            Endian::Little => u64::from_le_bytes(b),
            Endian::Big => u64::from_be_bytes(b),
        })
    }

    #[inline]
    pub fn read_i64(&mut self) -> Result<i64, String> {
        Ok(self.read_u64()? as i64)
    }

    pub fn read_cstring(&mut self) -> Result<String, String> {
        let start = self.pos;
        while self.pos < self.data.len() {
            if self.data[self.pos] == 0 {
                let raw = &self.data[start..self.pos];
                self.pos += 1;
                return Ok(String::from_utf8_lossy(raw).into_owned());
            }
            self.pos += 1;
        }
        Err("未找到以 NUL 结尾的字符串".to_string())
    }

    pub fn read_aligned_string_raw(&mut self) -> Result<Vec<u8>, String> {
        let len = self.read_i32()?;
        if len < 0 {
            return Err(format!("非法字符串负长度: {len}"));
        }
        let len = len as usize;
        if len == 0 {
            return Ok(Vec::new());
        }
        let raw = self.read_slice(len)?.to_vec();
        self.align(4)?;
        Ok(raw)
    }
}

pub struct BinWriter {
    pub buf: Vec<u8>,
    pub phase: usize,
    pub endian: Endian,
}

impl BinWriter {
    pub fn new(endian: Endian, phase: usize, capacity: usize) -> Self {
        Self {
            buf: Vec::with_capacity(capacity),
            phase: phase & 3,
            endian,
        }
    }

    #[inline]
    pub fn align(&mut self, alignment: usize) {
        let m = (self.buf.len() + self.phase) % alignment;
        if m != 0 {
            let pad = alignment - m;
            self.buf.resize(self.buf.len() + pad, 0);
        }
    }

    #[inline]
    pub fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    #[inline]
    pub fn write_u16(&mut self, v: u16) {
        let b = match self.endian {
            Endian::Little => v.to_le_bytes(),
            Endian::Big => v.to_be_bytes(),
        };
        self.buf.extend_from_slice(&b);
    }

    #[inline]
    pub fn write_i16(&mut self, v: i16) {
        self.write_u16(v as u16);
    }

    #[inline]
    pub fn write_u32(&mut self, v: u32) {
        let b = match self.endian {
            Endian::Little => v.to_le_bytes(),
            Endian::Big => v.to_be_bytes(),
        };
        self.buf.extend_from_slice(&b);
    }

    #[inline]
    pub fn write_i32(&mut self, v: i32) {
        self.write_u32(v as u32);
    }

    #[inline]
    pub fn write_u64(&mut self, v: u64) {
        let b = match self.endian {
            Endian::Little => v.to_le_bytes(),
            Endian::Big => v.to_be_bytes(),
        };
        self.buf.extend_from_slice(&b);
    }

    #[inline]
    pub fn write_i64(&mut self, v: i64) {
        self.write_u64(v as u64);
    }

    pub fn write_aligned_string_raw(&mut self, raw: &[u8]) {
        self.write_i32(raw.len() as i32);
        if !raw.is_empty() {
            self.buf.extend_from_slice(raw);
            self.align(4);
        }
    }
}

#[derive(Debug, Clone)]
pub struct TypeTreeNode {
    pub level: i32,
    pub type_name: String,
    pub field_name: String,
    pub byte_size: i32,
    pub index: i32,
    pub type_flags: i32,
    pub version: i32,
    pub meta_flag: i32,
    pub ref_type_hash: u64,
    pub children: Vec<TypeTreeNode>,
}

impl TypeTreeNode {
    #[inline]
    pub fn is_aligned(&self) -> bool {
        (self.meta_flag & K_ALIGN_BYTES) != 0
    }

    pub fn parse_blob(r: &mut BinReader, format_version: u32) -> Result<Self, String> {
        let node_count = r.read_i32()?;
        let string_buf_size = r.read_i32()?;
        if !(1..=200_000).contains(&node_count) || !(0..=16 * 1024 * 1024).contains(&string_buf_size)
        {
            return Err(format!(
                "TypeTree 节点数量或字符串缓冲区异常 ({node_count}, {string_buf_size})"
            ));
        }
        let stride = if format_version >= 19 { 32 } else { 24 };
        let nodes_raw = r.read_slice(node_count as usize * stride)?;
        let str_buf = r.read_slice(string_buf_size as usize)?;

        let mut flat = Vec::with_capacity(node_count as usize);
        let mut nr = BinReader::new(nodes_raw, r.endian, 0);
        for _ in 0..node_count {
            let version = nr.read_i16()? as i32;
            let level = nr.read_u8()? as i32;
            let type_flags = nr.read_u8()? as i32;
            let type_str_off = nr.read_u32()?;
            let name_str_off = nr.read_u32()?;
            let byte_size = nr.read_i32()?;
            let index = nr.read_i32()?;
            let meta_flag = nr.read_i32()?;
            let ref_type_hash = if format_version >= 19 {
                nr.read_u64()?
            } else {
                0
            };
            let type_name = resolve_typetree_string(str_buf, type_str_off);
            let field_name = resolve_typetree_string(str_buf, name_str_off);
            flat.push(TypeTreeNode {
                level,
                type_name,
                field_name,
                byte_size,
                index,
                type_flags,
                version,
                meta_flag,
                ref_type_hash,
                children: Vec::new(),
            });
        }
        build_tree_from_levels(flat)
    }

    pub fn parse_legacy(r: &mut BinReader, format_version: u32) -> Result<Self, String> {
        fn rec(r: &mut BinReader, ver: u32, level: i32) -> Result<TypeTreeNode, String> {
            if level > 128 {
                return Err("TypeTree 嵌套过深".to_string());
            }
            let type_name = r.read_cstring()?;
            let field_name = r.read_cstring()?;
            let byte_size = r.read_i32()?;
            if ver == 2 {
                let _var_count = r.read_i32()?;
            }
            let index = if ver != 3 { r.read_i32()? } else { 0 };
            let type_flags = r.read_i32()?;
            let version = r.read_i32()?;
            let meta_flag = if ver != 3 { r.read_i32()? } else { 0 };
            let child_count = r.read_i32()?;
            if !(0..=100_000).contains(&child_count) {
                return Err("非法 TypeTree 子节点数".to_string());
            }
            let mut children = Vec::with_capacity(child_count as usize);
            for _ in 0..child_count {
                children.push(rec(r, ver, level + 1)?);
            }
            Ok(TypeTreeNode {
                level,
                type_name,
                field_name,
                byte_size,
                index,
                type_flags,
                version,
                meta_flag,
                ref_type_hash: 0,
                children,
            })
        }
        rec(r, format_version, 0)
    }
}

fn build_tree_from_levels(flat: Vec<TypeTreeNode>) -> Result<TypeTreeNode, String> {
    if flat.is_empty() {
        return Err("空的 TypeTree".to_string());
    }
    let mut stack: Vec<TypeTreeNode> = Vec::with_capacity(16);
    for node in flat {
        while let Some(top) = stack.last() {
            if top.level >= node.level {
                let finished = stack.pop().unwrap();
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(finished);
                } else {
                    return Err("TypeTree 存在多个根节点".to_string());
                }
            } else {
                break;
            }
        }
        stack.push(node);
    }
    while stack.len() > 1 {
        let finished = stack.pop().unwrap();
        stack.last_mut().unwrap().children.push(finished);
    }
    Ok(stack.pop().unwrap())
}

fn resolve_typetree_string(str_buf: &[u8], value: u32) -> String {
    if (value & 0x8000_0000) == 0 {
        let off = value as usize;
        if off >= str_buf.len() {
            return off.to_string();
        }
        let end = str_buf[off..]
            .iter()
            .position(|&b| b == 0)
            .map(|p| off + p)
            .unwrap_or(str_buf.len());
        String::from_utf8_lossy(&str_buf[off..end]).into_owned()
    } else {
        let off = value & 0x7FFF_FFFF;
        common_string(off).unwrap_or("unknown").to_string()
    }
}

fn common_string(offset: u32) -> Option<&'static str> {
    Some(match offset {
        0 => "AABB",
        5 => "AnimationClip",
        19 => "AnimationCurve",
        34 => "AnimationState",
        49 => "Array",
        55 => "Base",
        60 => "BitField",
        69 => "bitset",
        76 => "bool",
        81 => "char",
        86 => "ColorRGBA",
        96 => "Component",
        106 => "data",
        111 => "deque",
        117 => "double",
        124 => "dynamic_array",
        138 => "FastPropertyName",
        155 => "first",
        161 => "float",
        167 => "Font",
        172 => "GameObject",
        183 => "Generic Mono",
        196 => "GradientNEW",
        208 => "GUID",
        213 => "GUIStyle",
        222 => "int",
        226 => "list",
        231 => "long long",
        241 => "map",
        245 => "Matrix4x4f",
        256 => "MdFour",
        263 => "MonoBehaviour",
        277 => "MonoScript",
        288 => "m_ByteSize",
        299 => "m_Curve",
        307 => "m_EditorClassIdentifier",
        331 => "m_EditorHideFlags",
        349 => "m_Enabled",
        359 => "m_ExtensionPtr",
        374 => "m_GameObject",
        387 => "m_Index",
        395 => "m_IsArray",
        405 => "m_IsStatic",
        416 => "m_MetaFlag",
        427 => "m_Name",
        434 => "m_ObjectHideFlags",
        452 => "m_PrefabInternal",
        469 => "m_PrefabParentObject",
        490 => "m_Script",
        499 => "m_StaticEditorFlags",
        519 => "m_Type",
        526 => "m_Version",
        536 => "Object",
        543 => "pair",
        548 => "PPtr<Component>",
        564 => "PPtr<GameObject>",
        581 => "PPtr<Material>",
        596 => "PPtr<MonoBehaviour>",
        616 => "PPtr<MonoScript>",
        633 => "PPtr<Object>",
        646 => "PPtr<Prefab>",
        659 => "PPtr<Sprite>",
        672 => "PPtr<TextAsset>",
        688 => "PPtr<Texture>",
        702 => "PPtr<Texture2D>",
        718 => "PPtr<Transform>",
        734 => "Prefab",
        741 => "Quaternionf",
        753 => "Rectf",
        759 => "RectInt",
        767 => "RectOffset",
        778 => "second",
        785 => "set",
        789 => "short",
        795 => "size",
        800 => "SInt16",
        807 => "SInt32",
        814 => "SInt64",
        821 => "SInt8",
        827 => "staticvector",
        840 => "string",
        847 => "TextAsset",
        857 => "TextMesh",
        866 => "Texture",
        874 => "Texture2D",
        884 => "Transform",
        894 => "TypelessData",
        907 => "UInt16",
        914 => "UInt32",
        921 => "UInt64",
        928 => "UInt8",
        934 => "unsigned int",
        947 => "unsigned long long",
        966 => "unsigned short",
        981 => "vector",
        988 => "Vector2f",
        997 => "Vector3f",
        1006 => "Vector4f",
        1015 => "m_ScriptingClassIdentifier",
        1042 => "Gradient",
        1051 => "Type*",
        1057 => "int2_storage",
        1070 => "int3_storage",
        1083 => "BoundsInt",
        1093 => "m_CorrespondingSourceObject",
        1121 => "m_PrefabInstance",
        1138 => "m_PrefabAsset",
        1152 => "FileSize",
        _ => return None,
    })
}

/// Lossless Unity TypeTree value DOM.
/// Stores raw bits for floats and raw bytes for strings so round-trip serialization
/// preserves NaN payloads, -0.0, and non-UTF8 obfuscated strings bit-for-bit.
#[derive(Debug, Clone)]
pub enum TtValue {
    Bool(u8),
    I64(i64),
    U64(u64),
    F32(u32),
    F64(u64),
    Str(Vec<u8>),
    Bytes(Vec<u8>),
    U32List(Vec<u32>),
    I32List(Vec<i32>),
    F32List(Vec<u32>),
    Pair(Box<(TtValue, TtValue)>),
    Array(Vec<TtValue>),
    Object(Vec<(String, TtValue)>),
    Null,
}

impl TtValue {
    pub fn unwrap_data(&self) -> &TtValue {
        let mut cur = self;
        while let TtValue::Object(fields) = cur {
            if fields.len() == 1 && fields[0].0 == "data" {
                cur = &fields[0].1;
            } else {
                break;
            }
        }
        cur
    }

    pub fn unwrap_data_mut(&mut self) -> &mut TtValue {
        if self.is_single_data_wrapper() {
            if let TtValue::Object(fields) = self {
                return fields[0].1.unwrap_data_mut();
            }
        }
        self
    }

    fn is_single_data_wrapper(&self) -> bool {
        matches!(self, TtValue::Object(f) if f.len() == 1 && f[0].0 == "data")
    }

    pub fn get(&self, name: &str) -> Option<&TtValue> {
        match self.unwrap_data() {
            TtValue::Object(fields) => fields.iter().find(|(k, _)| k == name).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut TtValue> {
        match self.unwrap_data_mut() {
            TtValue::Object(fields) => fields.iter_mut().find(|(k, _)| k == name).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self.unwrap_data() {
            TtValue::Bool(b) => Some(*b != 0),
            TtValue::I64(v) => Some(*v != 0),
            TtValue::U64(v) => Some(*v != 0),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self.unwrap_data() {
            TtValue::I64(v) => Some(*v),
            TtValue::U64(v) => i64::try_from(*v).ok(),
            TtValue::Bool(b) => Some(*b as i64),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self.unwrap_data() {
            TtValue::U64(v) => Some(*v),
            TtValue::I64(v) => u64::try_from(*v).ok(),
            TtValue::Bool(b) => Some(*b as u64),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self.unwrap_data() {
            TtValue::F32(bits) => Some(f32::from_bits(*bits) as f64),
            TtValue::F64(bits) => Some(f64::from_bits(*bits)),
            TtValue::I64(v) => Some(*v as f64),
            TtValue::U64(v) => Some(*v as f64),
            TtValue::Bool(b) => Some(if *b != 0 { 1.0 } else { 0.0 }),
            _ => None,
        }
    }

    pub fn as_f32_bits(&self) -> Option<u32> {
        match self.unwrap_data() {
            TtValue::F32(bits) => Some(*bits),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<String> {
        match self.unwrap_data() {
            TtValue::Str(raw) => Some(clean_string_bytes(raw)),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[TtValue]> {
        match self.unwrap_data() {
            TtValue::Array(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut Vec<TtValue>> {
        match self.unwrap_data_mut() {
            TtValue::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_u32_vec(&self) -> Option<Vec<u32>> {
        match self.unwrap_data() {
            TtValue::U32List(v) => Some(v.clone()),
            TtValue::I32List(v) => Some(v.iter().map(|&x| x as u32).collect()),
            TtValue::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(item.as_u64()? as u32);
                }
                Some(out)
            }
            _ => None,
        }
    }

    pub fn as_f32_vec(&self) -> Option<Vec<f32>> {
        match self.unwrap_data() {
            TtValue::F32List(v) => Some(v.iter().map(|&b| f32::from_bits(b)).collect()),
            TtValue::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(item.as_f64()? as f32);
                }
                Some(out)
            }
            _ => None,
        }
    }

    /// Returns Some(m_PathID) when `m_FileID == 0` and `m_PathID != 0`.
    pub fn local_pptr(&self) -> Option<i64> {
        let file_id = self.get("m_FileID")?.as_i64()?;
        let path_id = self.get("m_PathID")?.as_i64()?;
        if file_id == 0 && path_id != 0 {
            Some(path_id)
        } else {
            None
        }
    }
}

pub fn clean_string_bytes(raw: &[u8]) -> String {
    match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) => String::from_utf8_lossy(raw).into_owned(),
    }
}

struct ReadCtx<'a> {
    ref_types: &'a [SerializedType],
    has_registry: bool,
}

pub fn read_typetree(
    node: &TypeTreeNode,
    raw: &[u8],
    endian: Endian,
    phase: usize,
    ref_types: &[SerializedType],
    require_exact_end: bool,
) -> Result<TtValue, String> {
    let mut r = BinReader::new(raw, endian, phase);
    let mut ctx = ReadCtx {
        ref_types,
        has_registry: false,
    };
    let val = read_value(node, &mut r, &mut ctx, 0)?;
    if require_exact_end && r.pos != raw.len() {
        return Err(format!(
            "TypeTree 读取未精确消费全部字节 ({}/{})",
            r.pos,
            raw.len()
        ));
    }
    Ok(val)
}

/// Fast selective TypeTree reader for heavy assets (`Mesh`, `Material`, `AnimationClip`):
/// skips unwanted large subtrees (like `Mesh.m_Shapes.vertices`, `m_BindPose`, `m_VertexData.m_DataSize`)
/// in O(1) using fixed-stride pointer jumps without heap allocations!
pub fn read_typetree_root_filtered(
    node: &TypeTreeNode,
    raw: &[u8],
    endian: Endian,
    phase: usize,
    ref_types: &[SerializedType],
    keep_root_fields: &[&str],
) -> Result<TtValue, String> {
    let mut r = BinReader::new(raw, endian, phase);
    let mut ctx = ReadCtx {
        ref_types,
        has_registry: false,
    };
    let mut fields = Vec::with_capacity(keep_root_fields.len());
    for child in &node.children {
        if keep_root_fields.contains(&child.field_name.as_str()) {
            let v = if child.field_name == "m_Shapes" {
                read_mesh_shapes_channels_only(child, &mut r, &mut ctx)?
            } else if child.field_name == "m_VertexData" {
                read_vertex_data_count_only(child, &mut r, &mut ctx)?
            } else {
                read_value(child, &mut r, &mut ctx, 1)?
            };
            fields.push((child.field_name.clone(), v));
        } else {
            skip_value(child, &mut r, &mut ctx, 1)?;
        }
    }
    if node.is_aligned() {
        r.align(4)?;
    }
    Ok(TtValue::Object(fields))
}

fn read_mesh_shapes_channels_only(
    node: &TypeTreeNode,
    r: &mut BinReader,
    ctx: &mut ReadCtx,
) -> Result<TtValue, String> {
    let mut fields = Vec::new();
    for ch in &node.children {
        if ch.field_name == "channels" {
            fields.push((ch.field_name.clone(), read_value(ch, r, ctx, 2)?));
        } else {
            skip_value(ch, r, ctx, 2)?;
        }
    }
    if node.is_aligned() {
        r.align(4)?;
    }
    Ok(TtValue::Object(fields))
}

fn read_vertex_data_count_only(
    node: &TypeTreeNode,
    r: &mut BinReader,
    ctx: &mut ReadCtx,
) -> Result<TtValue, String> {
    let mut fields = Vec::new();
    for ch in &node.children {
        if ch.field_name == "m_VertexCount" {
            fields.push((ch.field_name.clone(), read_value(ch, r, ctx, 2)?));
        } else {
            skip_value(ch, r, ctx, 2)?;
        }
    }
    if node.is_aligned() {
        r.align(4)?;
    }
    Ok(TtValue::Object(fields))
}

/// Computes exact fixed byte stride when a node contains only 4-byte-aligned fixed-size scalars
/// (e.g. Vector3f=12, Matrix4x4f=64, BlendShapeVertex=40, SubMesh=48), enabling O(1) array skip!
fn fixed_4byte_stride(node: &TypeTreeNode, depth: usize) -> Option<usize> {
    if depth > 32 {
        return None;
    }
    match node.type_name.as_str() {
        "int" | "SInt32" | "unsigned int" | "UInt32" | "Type*" | "float" => Some(4),
        "long long" | "SInt64" | "unsigned long long" | "UInt64" | "FileSize" | "double" => Some(8),
        "bool" | "SInt8" | "UInt8" | "char" | "short" | "SInt16" | "unsigned short" | "UInt16" => {
            None
        }
        "string" | "TypelessData" | "ReferencedObject" | "ReferencedObjectData"
        | "ManagedReferencesRegistry" => None,
        _ if !node.children.is_empty() && node.children[0].type_name == "Array" => None,
        _ => {
            if node.children.is_empty() {
                return None;
            }
            let mut sum = 0usize;
            for c in &node.children {
                sum = sum.checked_add(fixed_4byte_stride(c, depth + 1)?)?;
            }
            Some(sum)
        }
    }
}

fn skip_value(
    node: &TypeTreeNode,
    r: &mut BinReader,
    ctx: &mut ReadCtx,
    depth: usize,
) -> Result<(), String> {
    if depth > 128 {
        return Err("TypeTree skip 递归超限".to_string());
    }
    let mut align = node.is_aligned();
    match node.type_name.as_str() {
        "bool" | "SInt8" | "UInt8" | "char" => {
            r.read_slice(1)?;
        }
        "short" | "SInt16" | "unsigned short" | "UInt16" => {
            r.read_slice(2)?;
        }
        "int" | "SInt32" | "unsigned int" | "UInt32" | "Type*" | "float" => {
            r.read_slice(4)?;
        }
        "long long" | "SInt64" | "unsigned long long" | "UInt64" | "FileSize" | "double" => {
            r.read_slice(8)?;
        }
        "string" => {
            let len = r.read_i32()?;
            if len < 0 {
                return Err("string 负长度".to_string());
            }
            if len > 0 {
                r.read_slice(len as usize)?;
                r.align(4)?;
            }
        }
        "TypelessData" => {
            let len = r.read_i32()?;
            if len < 0 {
                return Err("TypelessData 负长度".to_string());
            }
            r.read_slice(len as usize)?;
        }
        "pair" if node.children.len() == 2 => {
            skip_value(&node.children[0], r, ctx, depth + 1)?;
            skip_value(&node.children[1], r, ctx, depth + 1)?;
        }
        "ReferencedObject" => {
            let _ = read_value(node, r, ctx, depth)?;
            return Ok(());
        }
        _ if !node.children.is_empty() && node.children[0].type_name == "Array" => {
            let arr_node = &node.children[0];
            if arr_node.children.len() != 2 {
                return Err("非法 Array".to_string());
            }
            if arr_node.is_aligned() {
                align = true;
            }
            let count = r.read_i32()?;
            if count < 0 {
                return Err("Array 负长度".to_string());
            }
            let count = count as usize;
            let elem = &arr_node.children[1];
            let elem_t = elem.type_name.as_str();
            if matches!(elem_t, "bool" | "SInt8" | "UInt8" | "char") && !elem.is_aligned() {
                r.read_slice(count)?;
            } else if matches!(elem_t, "short" | "SInt16" | "unsigned short" | "UInt16")
                && !elem.is_aligned()
            {
                r.read_slice(count.checked_mul(2).ok_or("溢出")?)?;
            } else if let Some(stride) = fixed_4byte_stride(elem, 0) {
                r.read_slice(count.checked_mul(stride).ok_or("溢出")?)?;
            } else {
                for _ in 0..count {
                    skip_value(elem, r, ctx, depth + 1)?;
                }
            }
        }
        _ => {
            if let Some(stride) = fixed_4byte_stride(node, 0) {
                r.read_slice(stride)?;
            } else {
                let mut local_saved_reg = None;
                for child in &node.children {
                    if child.type_name == "ManagedReferencesRegistry" {
                        if ctx.has_registry {
                            continue;
                        }
                        local_saved_reg = Some(ctx.has_registry);
                        ctx.has_registry = true;
                    }
                    skip_value(child, r, ctx, depth + 1)?;
                }
                if let Some(prev) = local_saved_reg {
                    ctx.has_registry = prev;
                }
            }
        }
    }
    if align {
        r.align(4)?;
    }
    Ok(())
}

fn read_value(
    node: &TypeTreeNode,
    r: &mut BinReader,
    ctx: &mut ReadCtx,
    depth: usize,
) -> Result<TtValue, String> {
    if depth > 128 {
        return Err("TypeTree 递归层级超限".to_string());
    }
    let mut align = node.is_aligned();
    let t = node.type_name.as_str();

    let val = match t {
        "bool" => TtValue::Bool(r.read_u8()?),
        "SInt8" => TtValue::I64(r.read_i8()? as i64),
        "UInt8" | "char" => TtValue::U64(r.read_u8()? as u64),
        "short" | "SInt16" => TtValue::I64(r.read_i16()? as i64),
        "unsigned short" | "UInt16" => TtValue::U64(r.read_u16()? as u64),
        "int" | "SInt32" => TtValue::I64(r.read_i32()? as i64),
        "unsigned int" | "UInt32" | "Type*" => TtValue::U64(r.read_u32()? as u64),
        "long long" | "SInt64" => TtValue::I64(r.read_i64()?),
        "unsigned long long" | "UInt64" | "FileSize" => TtValue::U64(r.read_u64()?),
        "float" => TtValue::F32(r.read_u32()?),
        "double" => TtValue::F64(r.read_u64()?),
        "string" => TtValue::Str(r.read_aligned_string_raw()?),
        "TypelessData" => {
            let len = r.read_i32()?;
            if len < 0 {
                return Err("TypelessData 负长度".to_string());
            }
            TtValue::Bytes(r.read_slice(len as usize)?.to_vec())
        }
        "pair" if node.children.len() == 2 => {
            let first = read_value(&node.children[0], r, ctx, depth + 1)?;
            let second = read_value(&node.children[1], r, ctx, depth + 1)?;
            TtValue::Pair(Box::new((first, second)))
        }
        "ReferencedObject" => {
            let mut fields = Vec::with_capacity(node.children.len());
            for child in &node.children {
                if child.type_name == "ReferencedObjectData" {
                    if let Some(ref_node) = find_ref_type_node(&fields, ctx.ref_types)? {
                        let data_val = read_value(ref_node, r, ctx, depth + 1)?;
                        fields.push((child.field_name.clone(), data_val));
                    } else {
                        fields.push((child.field_name.clone(), TtValue::Null));
                    }
                } else {
                    let v = read_value(child, r, ctx, depth + 1)?;
                    fields.push((child.field_name.clone(), v));
                }
            }
            TtValue::Object(fields)
        }
        _ if !node.children.is_empty() && node.children[0].type_name == "Array" => {
            let arr_node = &node.children[0];
            if arr_node.children.len() != 2 {
                return Err("非法的 TypeTree Array 结构".to_string());
            }
            if arr_node.is_aligned() {
                align = true;
            }
            let count = r.read_i32()?;
            if count < 0 {
                return Err(format!("TypeTree 数组负长度: {count}"));
            }
            let count = count as usize;
            let elem = &arr_node.children[1];
            let elem_t = elem.type_name.as_str();
            let elem_align = elem.is_aligned();

            // Fast bulk paths for scalar primitive arrays (used heavily in AnimationClip & Meshes)
            match elem_t {
                "UInt8" | "char" if !elem_align => {
                    TtValue::Bytes(r.read_slice(count)?.to_vec())
                }
                "UInt32" | "unsigned int" | "Type*" => {
                    if count > r.remaining() / 4 {
                        return Err("UInt32 数组超出对象剩余长度".to_string());
                    }
                    let mut list = Vec::with_capacity(count);
                    for _ in 0..count {
                        list.push(r.read_u32()?);
                    }
                    if elem_align {
                        r.align(4)?;
                    }
                    TtValue::U32List(list)
                }
                "int" | "SInt32" => {
                    if count > r.remaining() / 4 {
                        return Err("SInt32 数组超出对象剩余长度".to_string());
                    }
                    let mut list = Vec::with_capacity(count);
                    for _ in 0..count {
                        list.push(r.read_i32()?);
                    }
                    if elem_align {
                        r.align(4)?;
                    }
                    TtValue::I32List(list)
                }
                "float" => {
                    if count > r.remaining() / 4 {
                        return Err("float 数组超出对象剩余长度".to_string());
                    }
                    let mut list = Vec::with_capacity(count);
                    for _ in 0..count {
                        list.push(r.read_u32()?);
                    }
                    if elem_align {
                        r.align(4)?;
                    }
                    TtValue::F32List(list)
                }
                _ => {
                    if count > r.remaining().saturating_add(1) {
                        return Err(format!("数组长度 ({count}) 超出剩余字节 ({})", r.remaining()));
                    }
                    let mut items = Vec::with_capacity(count.min(4096));
                    for _ in 0..count {
                        items.push(read_value(elem, r, ctx, depth + 1)?);
                    }
                    TtValue::Array(items)
                }
            }
        }
        _ => {
            let mut fields = Vec::with_capacity(node.children.len());
            let mut local_saved_reg = None;
            for child in &node.children {
                if child.type_name == "ManagedReferencesRegistry" {
                    if ctx.has_registry {
                        continue;
                    }
                    local_saved_reg = Some(ctx.has_registry);
                    ctx.has_registry = true;
                }
                let v = read_value(child, r, ctx, depth + 1)?;
                fields.push((child.field_name.clone(), v));
            }
            if let Some(prev) = local_saved_reg {
                ctx.has_registry = prev;
            }
            TtValue::Object(fields)
        }
    };

    if align {
        r.align(4)?;
    }
    Ok(val)
}

pub fn write_typetree(
    value: &TtValue,
    node: &TypeTreeNode,
    endian: Endian,
    phase: usize,
    ref_types: &[SerializedType],
    capacity_hint: usize,
) -> Result<Vec<u8>, String> {
    let mut w = BinWriter::new(endian, phase, capacity_hint);
    let mut ctx = ReadCtx {
        ref_types,
        has_registry: false,
    };
    write_value(value, node, &mut w, &mut ctx, 0)?;
    Ok(w.buf)
}

fn write_value(
    value: &TtValue,
    node: &TypeTreeNode,
    w: &mut BinWriter,
    ctx: &mut ReadCtx,
    depth: usize,
) -> Result<(), String> {
    if depth > 128 {
        return Err("TypeTree 写入嵌套过深".to_string());
    }
    let mut align = node.is_aligned();
    let t = node.type_name.as_str();

    match t {
        "bool" => {
            let b = match value {
                TtValue::Bool(raw) => *raw,
                other => u8::from(other.as_bool().ok_or("期望 bool")?),
            };
            w.write_u8(b);
        }
        "SInt8" => w.write_u8(value.as_i64().ok_or("期望 SInt8")? as i8 as u8),
        "UInt8" | "char" => w.write_u8(value.as_u64().ok_or("期望 UInt8")? as u8),
        "short" | "SInt16" => w.write_i16(value.as_i64().ok_or("期望 SInt16")? as i16),
        "unsigned short" | "UInt16" => w.write_u16(value.as_u64().ok_or("期望 UInt16")? as u16),
        "int" | "SInt32" => w.write_i32(value.as_i64().ok_or("期望 SInt32")? as i32),
        "unsigned int" | "UInt32" | "Type*" => {
            w.write_u32(value.as_u64().ok_or("期望 UInt32")? as u32)
        }
        "long long" | "SInt64" => w.write_i64(value.as_i64().ok_or("期望 SInt64")?),
        "unsigned long long" | "UInt64" | "FileSize" => {
            w.write_u64(value.as_u64().ok_or("期望 UInt64")?)
        }
        "float" => {
            let bits = match value {
                TtValue::F32(b) => *b,
                other => (other.as_f64().ok_or("期望 float")? as f32).to_bits(),
            };
            w.write_u32(bits);
        }
        "double" => {
            let bits = match value {
                TtValue::F64(b) => *b,
                other => other.as_f64().ok_or("期望 double")?.to_bits(),
            };
            w.write_u64(bits);
        }
        "string" => match value {
            TtValue::Str(raw) => w.write_aligned_string_raw(raw),
            _ => return Err("期望 string".to_string()),
        },
        "TypelessData" => match value {
            TtValue::Bytes(raw) => {
                w.write_i32(raw.len() as i32);
                w.buf.extend_from_slice(raw);
            }
            _ => return Err("期望 TypelessData".to_string()),
        },
        "pair" if node.children.len() == 2 => match value {
            TtValue::Pair(pair) => {
                write_value(&pair.0, &node.children[0], w, ctx, depth + 1)?;
                write_value(&pair.1, &node.children[1], w, ctx, depth + 1)?;
            }
            _ => return Err("期望 pair".to_string()),
        },
        "ReferencedObject" => match value {
            TtValue::Object(fields) => {
                for child in &node.children {
                    let fval = fields
                        .iter()
                        .find(|(k, _)| k == &child.field_name)
                        .map(|(_, v)| v)
                        .ok_or_else(|| format!("缺少 ReferencedObject 字段 {}", child.field_name))?;
                    if child.type_name == "ReferencedObjectData" {
                        if let Some(ref_node) = find_ref_type_node(fields, ctx.ref_types)? {
                            write_value(fval, ref_node, w, ctx, depth + 1)?;
                        }
                    } else {
                        write_value(fval, child, w, ctx, depth + 1)?;
                    }
                }
            }
            _ => return Err("期望 ReferencedObject".to_string()),
        },
        _ if !node.children.is_empty() && node.children[0].type_name == "Array" => {
            let arr_node = &node.children[0];
            if arr_node.is_aligned() {
                align = true;
            }
            let elem = &arr_node.children[1];
            match value {
                TtValue::Bytes(raw) => {
                    w.write_i32(raw.len() as i32);
                    w.buf.extend_from_slice(raw);
                    if elem.is_aligned() {
                        w.align(4);
                    }
                }
                TtValue::U32List(list) => {
                    w.write_i32(list.len() as i32);
                    for &item in list {
                        w.write_u32(item);
                    }
                    if elem.is_aligned() {
                        w.align(4);
                    }
                }
                TtValue::I32List(list) => {
                    w.write_i32(list.len() as i32);
                    for &item in list {
                        w.write_i32(item);
                    }
                    if elem.is_aligned() {
                        w.align(4);
                    }
                }
                TtValue::F32List(list) => {
                    w.write_i32(list.len() as i32);
                    for &bits in list {
                        w.write_u32(bits);
                    }
                    if elem.is_aligned() {
                        w.align(4);
                    }
                }
                TtValue::Array(items) => {
                    w.write_i32(items.len() as i32);
                    for item in items {
                        write_value(item, elem, w, ctx, depth + 1)?;
                    }
                }
                _ => return Err(format!("字段 `{}` 期望数组类型", node.field_name)),
            }
        }
        _ => match value {
            TtValue::Object(fields) => {
                let mut local_saved_reg = None;
                let mut cursor = 0usize;
                for child in &node.children {
                    if child.type_name == "ManagedReferencesRegistry" {
                        if ctx.has_registry {
                            continue;
                        }
                        local_saved_reg = Some(ctx.has_registry);
                        ctx.has_registry = true;
                    }
                    // Fast ordered match first, fallback to name lookup
                    let fval = if cursor < fields.len() && fields[cursor].0 == child.field_name {
                        let v = &fields[cursor].1;
                        cursor += 1;
                        v
                    } else {
                        fields
                            .iter()
                            .find(|(k, _)| k == &child.field_name)
                            .map(|(_, v)| v)
                            .ok_or_else(|| format!("缺少字段 `{}`", child.field_name))?
                    };
                    write_value(fval, child, w, ctx, depth + 1)?;
                }
                if let Some(prev) = local_saved_reg {
                    ctx.has_registry = prev;
                }
            }
            _ => return Err(format!("字段 `{}` 期望 Object 结构", node.field_name)),
        },
    }

    if align {
        w.align(4);
    }
    Ok(())
}

fn find_ref_type_node<'a>(
    fields: &[(String, TtValue)],
    ref_types: &'a [SerializedType],
) -> Result<Option<&'a TypeTreeNode>, String> {
    let typ = fields
        .iter()
        .find(|(k, _)| k == "type")
        .map(|(_, v)| v)
        .ok_or("ReferencedObject 缺少 type 字段")?;
    let cls = typ.get("class").and_then(|v| v.as_str()).unwrap_or_default();
    if cls.is_empty() {
        return Ok(None);
    }
    let ns = typ.get("ns").and_then(|v| v.as_str()).unwrap_or_default();
    let asm = typ.get("asm").and_then(|v| v.as_str()).unwrap_or_default();
    for rt in ref_types {
        if rt.class_name.as_deref() == Some(cls.as_str())
            && rt.namespace.as_deref() == Some(ns.as_str())
            && rt.assembly_name.as_deref() == Some(asm.as_str())
        {
            return Ok(rt.node.as_ref());
        }
    }
    Err(format!("未找到 ReferencedType: {cls} ({ns} / {asm})"))
}
