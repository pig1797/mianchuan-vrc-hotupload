use crate::lzma_native;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Cursor, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use xz2::read::XzDecoder;
use xz2::stream::Stream;

const MAX_META_BYTES: usize = 64 * 1024 * 1024;
const MAX_BLOCK_BYTES: usize = 3584 * 1024 * 1024;
const MAX_LZ4_BLOCK_BYTES: usize = 256 * 1024 * 1024;
const LZ4_CHUNK_SIZE: usize = 128 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundleCompression {
    None,
    Lzma,
    Lz4,
    Lz4Hc,
}

impl BundleCompression {
    pub fn name(self) -> &'static str {
        match self {
            BundleCompression::None => "NONE",
            BundleCompression::Lzma => "LZMA",
            BundleCompression::Lz4 => "LZ4",
            BundleCompression::Lz4Hc => "LZ4HC",
        }
    }

    pub fn from_flags(flags: u32) -> Self {
        match flags & 0x3F {
            0 => BundleCompression::None,
            1 => BundleCompression::Lzma,
            2 => BundleCompression::Lz4,
            _ => BundleCompression::Lz4Hc,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BlockInfo {
    pub uncompressed_size: u32,
    pub compressed_size: u32,
    pub flags: u16,
}

#[derive(Debug, Clone)]
pub struct DirectoryNode {
    pub index: usize,
    pub offset: u64,
    pub size: u64,
    pub flags: u32,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct UnityFsBundle {
    pub signature: String,
    pub format_version: u32,
    pub version_player: String,
    pub version_engine: String,
    pub bundle_size: u64,
    pub actual_file_size: u64,
    pub compressed_meta_size: u32,
    pub uncompressed_meta_size: u32,
    pub header_flags: u32,
    pub uses_block_alignment: bool,
    pub uses_new_archive_flags: bool,
    pub data_start: u64,
    pub uncompressed_data_hash: [u8; 16],
    pub blocks: Vec<BlockInfo>,
    pub nodes: Vec<DirectoryNode>,
}

impl UnityFsBundle {
    pub fn block_dir_at_end(&self) -> bool {
        (self.header_flags & 0x80) != 0
    }

    pub fn total_uncompressed_size(&self) -> u64 {
        self.blocks.iter().map(|b| b.uncompressed_size as u64).sum()
    }

    pub fn primary_compression(&self) -> BundleCompression {
        if let Some(first) = self.blocks.first() {
            return BundleCompression::from_flags(first.flags as u32);
        }
        BundleCompression::from_flags(self.header_flags)
    }

    pub fn inspect(path: &Path) -> Result<Self, String> {
        let meta = fs::metadata(path)
            .map_err(|e| format!("无法读取文件元数据 {}: {e}", path.display()))?;
        let actual_len = meta.len();
        if actual_len < 32 {
            return Err("文件过小，不是有效的 UnityFS 包".to_string());
        }

        let f = File::open(path).map_err(|e| format!("打开文件失败: {e}"))?;
        let mut r = BufReader::new(f);

        let signature = read_cstring(&mut r, 32)?;
        if signature != "UnityFS" {
            return Err(format!("不支持的资源包签名 {}（仅支持 UnityFS）", signature));
        }
        let format_version = read_u32_be(&mut r)?;
        if !(6..=8).contains(&format_version) {
            return Err(format!("不支持的 UnityFS 版本: {format_version}"));
        }
        let version_player = read_cstring(&mut r, 128)?;
        let version_engine = read_cstring(&mut r, 128)?;
        let bundle_size = read_u64_be(&mut r)?;
        let compressed_meta_size = read_u32_be(&mut r)?;
        let uncompressed_meta_size = read_u32_be(&mut r)?;
        let header_flags = read_u32_be(&mut r)?;

        if bundle_size < 32 || actual_len < bundle_size {
            return Err(format!(
                "UnityFS 文件大小异常 (declared={bundle_size}, actual={actual_len})"
            ));
        }
        if (compressed_meta_size as usize) > MAX_META_BYTES
            || (uncompressed_meta_size as usize) > MAX_META_BYTES
        {
            return Err("UnityFS 块目录元数据超出安全上限".to_string());
        }

        let ver = parse_engine_tuple(&version_engine);
        let uses_new_archive_flags = !(ver.0 < 2020
            || (ver.0 == 2020 && ver < (2020, 3, 34))
            || (ver.0 == 2021 && ver < (2021, 3, 2))
            || (ver.0 == 2022 && ver < (2022, 1, 1)));

        let encrypted = if uses_new_archive_flags {
            (header_flags & 0x1400) != 0
        } else {
            (header_flags & 0x0200) != 0
        };
        if encrypted {
            return Err("该 UnityFS 包启用了引擎级加密 (AssetBundleEncryption)，不支持直接解析".to_string());
        }

        let uses_block_alignment =
            format_version >= 7 || (ver.0 == 2019 && ver >= (2019, 4, 15));
        if uses_block_alignment {
            let pos = r.stream_position().map_err(|e| e.to_string())?;
            let aligned = (pos + 15) & !15;
            r.seek(SeekFrom::Start(aligned)).map_err(|e| e.to_string())?;
        }

        let after_header = r.stream_position().map_err(|e| e.to_string())?;
        let blocks_info_at_end = (header_flags & 0x80) != 0;
        let mut comp_meta = vec![0u8; compressed_meta_size as usize];
        if blocks_info_at_end {
            if bundle_size < compressed_meta_size as u64 {
                return Err("UnityFS 尾部元数据越界".to_string());
            }
            r.seek(SeekFrom::Start(bundle_size - compressed_meta_size as u64))
                .map_err(|e| e.to_string())?;
            r.read_exact(&mut comp_meta)
                .map_err(|e| format!("读取尾部块目录失败: {e}"))?;
            r.seek(SeekFrom::Start(after_header))
                .map_err(|e| e.to_string())?;
        } else {
            r.read_exact(&mut comp_meta)
                .map_err(|e| format!("读取头部块目录失败: {e}"))?;
        }

        let mut data_start = r.stream_position().map_err(|e| e.to_string())?;
        if uses_new_archive_flags && (header_flags & 0x200) != 0 {
            data_start = (data_start + 15) & !15;
        }

        let meta_raw =
            decompress_unity_block(&comp_meta, uncompressed_meta_size as usize, header_flags)?;
        let mut mr = Cursor::new(meta_raw.as_slice());
        let mut uncompressed_data_hash = [0u8; 16];
        mr.read_exact(&mut uncompressed_data_hash)
            .map_err(|e| format!("读取块目录哈希失败: {e}"))?;

        let block_count = read_i32_be(&mut mr)?;
        if !(0..=200_000).contains(&block_count) {
            return Err(format!("异常块数量: {block_count}"));
        }
        let mut blocks = Vec::with_capacity(block_count as usize);
        let mut total_uncompressed = 0u64;
        let mut total_compressed = 0u64;
        for _ in 0..block_count {
            let uncompressed_size = read_u32_be(&mut mr)?;
            let compressed_size = read_u32_be(&mut mr)?;
            let flags = read_u16_be(&mut mr)?;
            total_uncompressed = total_uncompressed.saturating_add(uncompressed_size as u64);
            total_compressed = total_compressed.saturating_add(compressed_size as u64);
            blocks.push(BlockInfo {
                uncompressed_size,
                compressed_size,
                flags,
            });
        }

        let data_limit = if blocks_info_at_end {
            bundle_size - compressed_meta_size as u64
        } else {
            bundle_size
        };
        if data_start + total_compressed > data_limit {
            return Err("UnityFS 压缩数据块超出文件物理边界".to_string());
        }

        let node_count = read_i32_be(&mut mr)?;
        if !(0..=10_000).contains(&node_count) {
            return Err(format!("异常目录节点数: {node_count}"));
        }
        let mut nodes = Vec::with_capacity(node_count as usize);
        for index in 0..(node_count as usize) {
            let offset = read_u64_be(&mut mr)?;
            let size = read_u64_be(&mut mr)?;
            let flags = read_u32_be(&mut mr)?;
            let name = read_cstring(&mut mr, 2048)?;
            if offset.saturating_add(size) > total_uncompressed {
                return Err(format!("目录节点 {} 越界", name));
            }
            nodes.push(DirectoryNode {
                index,
                offset,
                size,
                flags,
                name,
            });
        }

        Ok(Self {
            signature,
            format_version,
            version_player,
            version_engine,
            bundle_size,
            actual_file_size: actual_len,
            compressed_meta_size,
            uncompressed_meta_size,
            header_flags,
            uses_block_alignment,
            uses_new_archive_flags,
            data_start,
            uncompressed_data_hash,
            blocks,
            nodes,
        })
    }

    pub fn read_engine_version_fast(path: &Path) -> Result<String, String> {
        let f = File::open(path).map_err(|e| format!("打开文件失败: {e}"))?;
        let mut r = BufReader::new(f);
        let sig = read_cstring(&mut r, 32)?;
        if sig != "UnityFS" {
            return Err(format!("不支持的签名: {sig}"));
        }
        let _ver = read_u32_be(&mut r)?;
        let _player = read_cstring(&mut r, 128)?;
        read_cstring(&mut r, 128)
    }

    pub fn unpack_payload_to_file(
        &self,
        src_path: &Path,
        dst_payload_path: &Path,
        cancelled: Option<&AtomicBool>,
        on_progress: Option<&(dyn Fn(u64, u64) + Sync)>,
    ) -> Result<u64, String> {
        let mut src = BufReader::with_capacity(
            1024 * 1024,
            File::open(src_path).map_err(|e| format!("打开源包失败: {e}"))?,
        );
        src.seek(SeekFrom::Start(self.data_start))
            .map_err(|e| format!("定位数据区失败: {e}"))?;

        let dst_file = File::create(dst_payload_path)
            .map_err(|e| format!("创建临时解压文件失败: {e}"))?;
        let mut dst = BufWriter::with_capacity(4 * 1024 * 1024, dst_file);

        let total_uncomp = self.total_uncompressed_size();
        let mut written_total: u64 = 0;
        let mut copy_buf = vec![0u8; 1024 * 1024];

        for (idx, block) in self.blocks.iter().enumerate() {
            if let Some(flag) = cancelled {
                if flag.load(Ordering::Relaxed) {
                    return Err("操作已取消".to_string());
                }
            }
            let comp_type = block.flags & 0x3F;
            let csize = block.compressed_size as usize;
            let usize_len = block.uncompressed_size as usize;
            if usize_len > MAX_BLOCK_BYTES {
                return Err(format!("块 #{idx} 解压尺寸超过 3.5 GiB 上限: {usize_len}"));
            }
            if (comp_type == 2 || comp_type == 3) && usize_len > MAX_LZ4_BLOCK_BYTES {
                return Err(format!("LZ4 块 #{idx} 解压尺寸异常过大: {usize_len}"));
            }
            match comp_type {
                0 => {
                    let mut rem = csize;
                    while rem > 0 {
                        let want = rem.min(copy_buf.len());
                        src.read_exact(&mut copy_buf[..want])
                            .map_err(|e| format!("读取未压缩块 #{idx} 失败: {e}"))?;
                        dst.write_all(&copy_buf[..want])
                            .map_err(|e| format!("写入解压块 #{idx} 失败: {e}"))?;
                        rem -= want;
                        written_total += want as u64;
                    }
                }
                1 => {
                    if csize < 5 {
                        return Err(format!("块 #{idx} LZMA 属性头不完整"));
                    }
                    let mut props = [0u8; 5];
                    src.read_exact(&mut props)
                        .map_err(|e| format!("读取 LZMA 属性头失败: {e}"))?;
                    // Use u64::MAX (unknown size) in the LZMA_ALONE header so both
                    // EOS-marked streams (standard Unity worlds) and non-EOS streams
                    // (VRChat avatars) decode cleanly up to exact usize_len bytes.
                    let lzma_hdr = build_lzma_alone_header(&props, u64::MAX);
                    let limited = (&mut src).take((csize - 5) as u64);
                    let chained = Cursor::new(lzma_hdr).chain(limited);
                    let stream = Stream::new_lzma_decoder(u64::MAX)
                        .map_err(|e| format!("创建 LZMA 解码器失败: {e}"))?;
                    let mut dec = XzDecoder::new_stream(chained, stream);
                    let mut rem = usize_len;
                    while rem > 0 {
                        if let Some(flag) = cancelled {
                            if flag.load(Ordering::Relaxed) {
                                return Err("操作已取消".to_string());
                            }
                        }
                        let want = rem.min(copy_buf.len());
                        let n = dec
                            .read(&mut copy_buf[..want])
                            .map_err(|e| format!("LZMA 块 #{idx} 解压失败: {e}"))?;
                        if n == 0 {
                            return Err(format!("LZMA 块 #{idx} 提前结束 (剩余 {rem} B)"));
                        }
                        dst.write_all(&copy_buf[..n])
                            .map_err(|e| format!("写入 LZMA 解压数据失败: {e}"))?;
                        rem -= n;
                        written_total += n as u64;
                        if let Some(cb) = on_progress {
                            cb(written_total, total_uncomp);
                        }
                    }
                    let mut inner_chained = dec.into_inner();
                    let mut sink = std::io::sink();
                    let _ = std::io::copy(&mut inner_chained, &mut sink);
                }
                2 | 3 => {
                    let mut comp = vec![0u8; csize];
                    src.read_exact(&mut comp)
                        .map_err(|e| format!("读取 LZ4 块 #{idx} 失败: {e}"))?;
                    let raw = lz4_flex::block::decompress(&comp, usize_len)
                        .map_err(|e| format!("LZ4 块 #{idx} 解压失败: {e}"))?;
                    dst.write_all(&raw)
                        .map_err(|e| format!("写入 LZ4 解压数据失败: {e}"))?;
                    written_total += raw.len() as u64;
                }
                other => return Err(format!("不支持的 UnityFS 块压缩类型: {other}")),
            }
            if let Some(cb) = on_progress {
                cb(written_total, total_uncomp);
            }
        }
        dst.flush().map_err(|e| format!("刷新解压文件失败: {e}"))?;
        Ok(written_total)
    }

    pub fn read_node_from_payload(
        payload_path: &Path,
        node: &DirectoryNode,
    ) -> Result<Vec<u8>, String> {
        let mut f = File::open(payload_path).map_err(|e| format!("打开 payload 失败: {e}"))?;
        f.seek(SeekFrom::Start(node.offset))
            .map_err(|e| format!("定位节点 {} 失败: {e}", node.name))?;
        let mut buf = vec![0u8; node.size as usize];
        f.read_exact(&mut buf)
            .map_err(|e| format!("读取节点 {} 失败: {e}", node.name))?;
        Ok(buf)
    }

    pub fn write_uncompressed_bundle(
        &self,
        src_payload_path: &Path,
        replaced_nodes: &HashMap<usize, Vec<u8>>,
        new_engine_version: Option<&str>,
        new_node_names: Option<&HashMap<usize, String>>,
        out_raw_bundle_path: &Path,
    ) -> Result<(Vec<DirectoryNode>, u64, u64), String> {
        let mut new_nodes = Vec::with_capacity(self.nodes.len());
        let mut cursor: u64 = 0;
        for node in &self.nodes {
            let size = match replaced_nodes.get(&node.index) {
                Some(custom) => custom.len() as u64,
                None => node.size,
            };
            let name = new_node_names
                .and_then(|m| m.get(&node.index))
                .cloned()
                .unwrap_or_else(|| node.name.clone());
            new_nodes.push(DirectoryNode {
                index: node.index,
                offset: cursor,
                size,
                flags: node.flags,
                name,
            });
            cursor = cursor.checked_add(size).ok_or("payload 总大小溢出")?;
        }
        if cursor > u32::MAX as u64 {
            return Err(format!("未压缩 payload 超过 4 GiB 上限: {cursor}"));
        }

        let block_info = BlockInfo {
            uncompressed_size: cursor as u32,
            compressed_size: cursor as u32,
            flags: 0x0040,
        };
        let blocks_dir_bytes = encode_block_and_dir_info(&[0u8; 16], &[block_info], &new_nodes);
        let engine = new_engine_version.unwrap_or(&self.version_engine);
        let flags: u32 = 0x40;

        let mut out = BufWriter::with_capacity(
            4 * 1024 * 1024,
            File::create(out_raw_bundle_path)
                .map_err(|e| format!("创建 raw bundle 失败: {e}"))?,
        );

        let header_placeholder = build_header_bytes(
            &self.signature,
            self.format_version,
            &self.version_player,
            engine,
            0,
            blocks_dir_bytes.len() as u32,
            blocks_dir_bytes.len() as u32,
            flags,
            self.uses_block_alignment,
        );
        out.write_all(&header_placeholder)
            .map_err(|e| format!("写入 raw 头失败: {e}"))?;
        out.write_all(&blocks_dir_bytes)
            .map_err(|e| format!("写入 raw 目录失败: {e}"))?;
        let data_offset = (header_placeholder.len() + blocks_dir_bytes.len()) as u64;

        let mut src_f =
            File::open(src_payload_path).map_err(|e| format!("打开源 payload 失败: {e}"))?;
        let mut copy_buf = vec![0u8; 4 * 1024 * 1024];
        for orig in &self.nodes {
            if let Some(custom) = replaced_nodes.get(&orig.index) {
                out.write_all(custom)
                    .map_err(|e| format!("写入修改节点失败: {e}"))?;
            } else {
                src_f
                    .seek(SeekFrom::Start(orig.offset))
                    .map_err(|e| format!("定位原节点失败: {e}"))?;
                let mut rem = orig.size;
                while rem > 0 {
                    let want = (rem as usize).min(copy_buf.len());
                    src_f
                        .read_exact(&mut copy_buf[..want])
                        .map_err(|e| format!("读取原节点失败: {e}"))?;
                    out.write_all(&copy_buf[..want])
                        .map_err(|e| format!("复制原节点失败: {e}"))?;
                    rem -= want as u64;
                }
            }
        }
        out.flush().map_err(|e| format!("刷新 raw bundle 失败: {e}"))?;
        let mut f = out.into_inner().map_err(|e| e.to_string())?;
        let total_size = data_offset + cursor;
        let final_header = build_header_bytes(
            &self.signature,
            self.format_version,
            &self.version_player,
            engine,
            total_size,
            blocks_dir_bytes.len() as u32,
            blocks_dir_bytes.len() as u32,
            flags,
            self.uses_block_alignment,
        );
        f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        f.write_all(&final_header).map_err(|e| e.to_string())?;
        f.flush().map_err(|e| e.to_string())?;
        Ok((new_nodes, data_offset, cursor))
    }

    pub fn pack_raw_bundle(
        raw_bundle_path: &Path,
        out_path: &Path,
        compression: BundleCompression,
        block_dir_at_end: bool,
        cancelled: Option<&AtomicBool>,
        on_progress: Option<&(dyn Fn(u64, u64) + Sync)>,
    ) -> Result<u64, String> {
        let raw = UnityFsBundle::inspect(raw_bundle_path)?;
        let data_len = raw.total_uncompressed_size();
        let data_offset = raw.data_start;
        if data_len == 0 || data_len > u32::MAX as u64 {
            return Err(format!("无效的 raw payload 大小: {data_len}"));
        }

        let tmp_out = out_path.with_extension(format!(
            "packing-{}.tmp",
            uuid::Uuid::new_v4().simple()
        ));
        let tmp_lzma = out_path.with_extension(format!(
            "lzma-{}.tmp",
            uuid::Uuid::new_v4().simple()
        ));

        let res = (|| -> Result<u64, String> {
            match compression {
                BundleCompression::Lzma => {
                    let threads = if std::thread::available_parallelism()
                        .map(|n| n.get())
                        .unwrap_or(1)
                        >= 2
                    {
                        2
                    } else {
                        1
                    };
                    lzma_native::encode_unity_lzma_stream(
                        raw_bundle_path,
                        data_offset,
                        data_len,
                        &tmp_lzma,
                        threads,
                        cancelled,
                        on_progress,
                    )?;
                    let packed_len = fs::metadata(&tmp_lzma)
                        .map_err(|e| format!("读取 LZMA 临时文件大小失败: {e}"))?
                        .len();
                    if packed_len < 10 || packed_len > u32::MAX as u64 {
                        return Err(format!("LZMA 压缩输出尺寸异常: {packed_len}"));
                    }
                    let block = BlockInfo {
                        uncompressed_size: data_len as u32,
                        compressed_size: packed_len as u32,
                        flags: 65,
                    };
                    let info_raw = encode_block_and_dir_info(&[0u8; 16], &[block], &raw.nodes);
                    let info_packed = lz4_flex::block::compress(&info_raw);
                    let flags: u32 = 0x43 | if block_dir_at_end { 0x80 } else { 0 };

                    let header_placeholder = build_header_bytes(
                        &raw.signature,
                        raw.format_version,
                        &raw.version_player,
                        &raw.version_engine,
                        0,
                        info_packed.len() as u32,
                        info_raw.len() as u32,
                        flags,
                        raw.uses_block_alignment,
                    );
                    let mut out = BufWriter::with_capacity(
                        4 * 1024 * 1024,
                        File::create(&tmp_out).map_err(|e| format!("创建输出文件失败: {e}"))?,
                    );
                    out.write_all(&header_placeholder).map_err(|e| e.to_string())?;
                    if !block_dir_at_end {
                        out.write_all(&info_packed).map_err(|e| e.to_string())?;
                    }
                    let mut lz = BufReader::with_capacity(
                        1024 * 1024,
                        File::open(&tmp_lzma).map_err(|e| e.to_string())?,
                    );
                    std::io::copy(&mut lz, &mut out).map_err(|e| e.to_string())?;
                    if block_dir_at_end {
                        out.write_all(&info_packed).map_err(|e| e.to_string())?;
                    }
                    out.flush().map_err(|e| e.to_string())?;
                    let mut f = out.into_inner().map_err(|e| e.to_string())?;
                    let total_size = f.stream_position().map_err(|e| e.to_string())?;
                    let final_header = build_header_bytes(
                        &raw.signature,
                        raw.format_version,
                        &raw.version_player,
                        &raw.version_engine,
                        total_size,
                        info_packed.len() as u32,
                        info_raw.len() as u32,
                        flags,
                        raw.uses_block_alignment,
                    );
                    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
                    f.write_all(&final_header).map_err(|e| e.to_string())?;
                    f.sync_all().map_err(|e| e.to_string())?;
                    Ok(total_size)
                }
                BundleCompression::Lz4 | BundleCompression::Lz4Hc => {
                    let mut src = BufReader::with_capacity(
                        4 * 1024 * 1024,
                        File::open(raw_bundle_path).map_err(|e| e.to_string())?,
                    );
                    src.seek(SeekFrom::Start(data_offset))
                        .map_err(|e| e.to_string())?;
                    let mut data_tmp = BufWriter::with_capacity(
                        4 * 1024 * 1024,
                        File::create(&tmp_lzma).map_err(|e| e.to_string())?,
                    );
                    let mut blocks = Vec::new();
                    let mut buf = vec![0u8; LZ4_CHUNK_SIZE];
                    let mut rem = data_len;
                    let mut done: u64 = 0;
                    let comp_flag: u16 = if compression == BundleCompression::Lz4Hc {
                        3
                    } else {
                        2
                    };
                    while rem > 0 {
                        if let Some(flag) = cancelled {
                            if flag.load(Ordering::Relaxed) {
                                return Err("操作已取消".to_string());
                            }
                        }
                        let want = (rem as usize).min(LZ4_CHUNK_SIZE);
                        src.read_exact(&mut buf[..want]).map_err(|e| e.to_string())?;
                        let comp = lz4_flex::block::compress(&buf[..want]);
                        if comp.len() < want {
                            data_tmp.write_all(&comp).map_err(|e| e.to_string())?;
                            blocks.push(BlockInfo {
                                uncompressed_size: want as u32,
                                compressed_size: comp.len() as u32,
                                flags: comp_flag,
                            });
                        } else {
                            data_tmp.write_all(&buf[..want]).map_err(|e| e.to_string())?;
                            blocks.push(BlockInfo {
                                uncompressed_size: want as u32,
                                compressed_size: want as u32,
                                flags: 0,
                            });
                        }
                        rem -= want as u64;
                        done += want as u64;
                        if let Some(cb) = on_progress {
                            cb(done, data_len);
                        }
                    }
                    data_tmp.flush().map_err(|e| e.to_string())?;
                    drop(data_tmp);

                    let info_raw = encode_block_and_dir_info(&[0u8; 16], &blocks, &raw.nodes);
                    let info_packed = lz4_flex::block::compress(&info_raw);
                    let flags: u32 = 0x43 | if block_dir_at_end { 0x80 } else { 0 };
                    let header_placeholder = build_header_bytes(
                        &raw.signature,
                        raw.format_version,
                        &raw.version_player,
                        &raw.version_engine,
                        0,
                        info_packed.len() as u32,
                        info_raw.len() as u32,
                        flags,
                        raw.uses_block_alignment,
                    );
                    let mut out = BufWriter::with_capacity(
                        4 * 1024 * 1024,
                        File::create(&tmp_out).map_err(|e| e.to_string())?,
                    );
                    out.write_all(&header_placeholder).map_err(|e| e.to_string())?;
                    if !block_dir_at_end {
                        out.write_all(&info_packed).map_err(|e| e.to_string())?;
                    }
                    let mut lz = BufReader::with_capacity(
                        1024 * 1024,
                        File::open(&tmp_lzma).map_err(|e| e.to_string())?,
                    );
                    std::io::copy(&mut lz, &mut out).map_err(|e| e.to_string())?;
                    if block_dir_at_end {
                        out.write_all(&info_packed).map_err(|e| e.to_string())?;
                    }
                    out.flush().map_err(|e| e.to_string())?;
                    let mut f = out.into_inner().map_err(|e| e.to_string())?;
                    let total_size = f.stream_position().map_err(|e| e.to_string())?;
                    let final_header = build_header_bytes(
                        &raw.signature,
                        raw.format_version,
                        &raw.version_player,
                        &raw.version_engine,
                        total_size,
                        info_packed.len() as u32,
                        info_raw.len() as u32,
                        flags,
                        raw.uses_block_alignment,
                    );
                    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
                    f.write_all(&final_header).map_err(|e| e.to_string())?;
                    f.sync_all().map_err(|e| e.to_string())?;
                    Ok(total_size)
                }
                BundleCompression::None => {
                    fs::copy(raw_bundle_path, &tmp_out).map_err(|e| e.to_string())?;
                    Ok(fs::metadata(&tmp_out).map_err(|e| e.to_string())?.len())
                }
            }
        })();

        let _ = fs::remove_file(&tmp_lzma);
        match res {
            Ok(sz) => {
                if out_path.exists() {
                    let _ = fs::remove_file(out_path);
                }
                fs::rename(&tmp_out, out_path)
                    .map_err(|e| format!("移动最终包到目标路径失败: {e}"))?;
                Ok(sz)
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp_out);
                Err(e)
            }
        }
    }
}

fn build_header_bytes(
    signature: &str,
    format_version: u32,
    version_player: &str,
    version_engine: &str,
    total_size: u64,
    comp_meta_size: u32,
    uncomp_meta_size: u32,
    flags: u32,
    align16: bool,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(128);
    out.extend_from_slice(signature.as_bytes());
    out.push(0);
    out.extend_from_slice(&format_version.to_be_bytes());
    out.extend_from_slice(version_player.as_bytes());
    out.push(0);
    out.extend_from_slice(version_engine.as_bytes());
    out.push(0);
    out.extend_from_slice(&total_size.to_be_bytes());
    out.extend_from_slice(&comp_meta_size.to_be_bytes());
    out.extend_from_slice(&uncomp_meta_size.to_be_bytes());
    out.extend_from_slice(&flags.to_be_bytes());
    if align16 {
        while (out.len() & 15) != 0 {
            out.push(0);
        }
    }
    out
}

fn encode_block_and_dir_info(
    hash: &[u8; 16],
    blocks: &[BlockInfo],
    nodes: &[DirectoryNode],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(64 + blocks.len() * 10 + nodes.len() * 64);
    out.extend_from_slice(hash);
    out.extend_from_slice(&(blocks.len() as i32).to_be_bytes());
    for b in blocks {
        out.extend_from_slice(&b.uncompressed_size.to_be_bytes());
        out.extend_from_slice(&b.compressed_size.to_be_bytes());
        out.extend_from_slice(&b.flags.to_be_bytes());
    }
    out.extend_from_slice(&(nodes.len() as i32).to_be_bytes());
    for n in nodes {
        out.extend_from_slice(&n.offset.to_be_bytes());
        out.extend_from_slice(&n.size.to_be_bytes());
        out.extend_from_slice(&n.flags.to_be_bytes());
        out.extend_from_slice(n.name.as_bytes());
        out.push(0);
    }
    out
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| format!("无法打开文件计算 SHA-256: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:X}", hasher.finalize()))
}

pub fn parse_engine_tuple(version_engine: &str) -> (u32, u32, u32) {
    let mut nums = [0u32; 3];
    let mut idx = 0usize;
    let mut cur = 0u32;
    let mut in_num = false;
    for ch in version_engine.bytes() {
        if ch.is_ascii_digit() {
            cur = cur.saturating_mul(10).saturating_add((ch - b'0') as u32);
            in_num = true;
        } else if in_num {
            if idx < 3 {
                nums[idx] = cur;
                idx += 1;
            }
            cur = 0;
            in_num = false;
            if idx >= 3 {
                break;
            }
        }
    }
    if in_num && idx < 3 {
        nums[idx] = cur;
    }
    (nums[0], nums[1], nums[2])
}

fn build_lzma_alone_header(props5: &[u8], uncompressed_size: u64) -> [u8; 13] {
    let mut header = [0u8; 13];
    header[0..5].copy_from_slice(&props5[0..5]);
    header[5..13].copy_from_slice(&uncompressed_size.to_le_bytes());
    header
}

fn decompress_unity_block(
    comp: &[u8],
    uncompressed_size: usize,
    flags: u32,
) -> Result<Vec<u8>, String> {
    match flags & 0x3F {
        0 => Ok(comp.to_vec()),
        1 => {
            if comp.len() < 5 {
                return Err("LZMA 块缺少 5 字节属性头".to_string());
            }
            let hdr = build_lzma_alone_header(&comp[..5], u64::MAX);
            let mut alone = Vec::with_capacity(13 + comp.len() - 5);
            alone.extend_from_slice(&hdr);
            alone.extend_from_slice(&comp[5..]);
            let stream = Stream::new_lzma_decoder(u64::MAX).map_err(|e| e.to_string())?;
            let mut dec = XzDecoder::new_stream(Cursor::new(alone), stream);
            let mut out = vec![0u8; uncompressed_size];
            dec.read_exact(&mut out).map_err(|e| format!("LZMA 元数据解压失败: {e}"))?;
            Ok(out)
        }
        2 | 3 => lz4_flex::block::decompress(comp, uncompressed_size)
            .map_err(|e| format!("LZ4 元数据解压失败: {e}")),
        other => Err(format!("不支持的元数据压缩类型: {other}")),
    }
}

fn read_u16_be<R: Read>(r: &mut R) -> Result<u16, String> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u16::from_be_bytes(b))
}
fn read_u32_be<R: Read>(r: &mut R) -> Result<u32, String> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u32::from_be_bytes(b))
}
fn read_i32_be<R: Read>(r: &mut R) -> Result<i32, String> {
    Ok(read_u32_be(r)? as i32)
}
fn read_u64_be<R: Read>(r: &mut R) -> Result<u64, String> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u64::from_be_bytes(b))
}
fn read_cstring<R: Read>(r: &mut R, limit: usize) -> Result<String, String> {
    let mut out = Vec::new();
    let mut b = [0u8; 1];
    for _ in 0..limit {
        r.read_exact(&mut b).map_err(|e| e.to_string())?;
        if b[0] == 0 {
            return Ok(String::from_utf8_lossy(&out).to_string());
        }
        out.push(b[0]);
    }
    Err("CString 超过最大长度限制".to_string())
}
