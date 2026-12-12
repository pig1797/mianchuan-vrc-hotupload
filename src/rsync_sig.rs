use blake2::digest::consts::U32;
use blake2::{Blake2b, Digest};
use md5::Md5;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

type Blake2b256 = Blake2b<U32>;

const RS_BLAKE2_SIG_MAGIC: u32 = 0x7273_0137;
const BLOCK_LEN: usize = 2048;
const STRONG_LEN: usize = 32;
const CHAR_OFFSET: u32 = 31;

pub struct SignatureResult {
    pub source_md5: [u8; 16],
    pub signature_md5: [u8; 16],
    pub source_size: u64,
    pub signature_size: u64,
}

#[inline]
fn rollsum_digest(block: &[u8]) -> u32 {
    let mut s1: u32 = 0;
    let mut s2: u32 = 0;
    for &b in block {
        s1 = s1.wrapping_add(b as u32);
        s2 = s2.wrapping_add(s1);
    }
    let len = block.len() as u32;
    s1 = s1.wrapping_add(len.wrapping_mul(CHAR_OFFSET));
    s2 = s2.wrapping_add(
        len.wrapping_mul(len.wrapping_add(1))
            .wrapping_div(2)
            .wrapping_mul(CHAR_OFFSET),
    );
    (s2 << 16) | (s1 & 0xFFFF)
}

pub fn compute_signature_bytes(data: &[u8]) -> Vec<u8> {
    let blocks = (data.len() + BLOCK_LEN - 1) / BLOCK_LEN;
    let mut out = Vec::with_capacity(12 + blocks * (4 + STRONG_LEN));
    out.extend_from_slice(&RS_BLAKE2_SIG_MAGIC.to_be_bytes());
    out.extend_from_slice(&(BLOCK_LEN as u32).to_be_bytes());
    out.extend_from_slice(&(STRONG_LEN as u32).to_be_bytes());
    for chunk in data.chunks(BLOCK_LEN) {
        let weak = rollsum_digest(chunk);
        out.extend_from_slice(&weak.to_be_bytes());
        let strong = Blake2b256::digest(chunk);
        out.extend_from_slice(&strong[..STRONG_LEN]);
    }
    out
}

pub fn generate_signature_file(
    source_path: &Path,
    target_path: &Path,
    cancelled: Option<&AtomicBool>,
) -> Result<SignatureResult, String> {
    let src_file = File::open(source_path).map_err(|e| format!("打开源文件计算签名失败: {e}"))?;
    let mut reader = BufReader::with_capacity(4 * 1024 * 1024, src_file);
    let dst_file = File::create(target_path).map_err(|e| format!("创建签名文件失败: {e}"))?;
    let mut writer = BufWriter::with_capacity(1024 * 1024, dst_file);

    let mut src_md5 = Md5::new();
    let mut sig_md5 = Md5::new();
    let mut source_size: u64 = 0;
    let mut signature_size: u64 = 0;

    let mut header = [0u8; 12];
    header[0..4].copy_from_slice(&RS_BLAKE2_SIG_MAGIC.to_be_bytes());
    header[4..8].copy_from_slice(&(BLOCK_LEN as u32).to_be_bytes());
    header[8..12].copy_from_slice(&(STRONG_LEN as u32).to_be_bytes());
    writer
        .write_all(&header)
        .map_err(|e| format!("写入签名头失败: {e}"))?;
    sig_md5.update(&header);
    signature_size += 12;

    let mut buf = [0u8; BLOCK_LEN];
    let mut entry = [0u8; 4 + STRONG_LEN];

    loop {
        if let Some(flag) = cancelled {
            if flag.load(Ordering::Relaxed) {
                return Err("操作已取消".to_string());
            }
        }
        let mut filled = 0;
        while filled < BLOCK_LEN {
            let n = reader
                .read(&mut buf[filled..])
                .map_err(|e| format!("读取源文件失败: {e}"))?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        if filled == 0 {
            break;
        }
        let chunk = &buf[..filled];
        source_size += filled as u64;
        src_md5.update(chunk);

        let weak = rollsum_digest(chunk);
        let strong = Blake2b256::digest(chunk);
        entry[0..4].copy_from_slice(&weak.to_be_bytes());
        entry[4..36].copy_from_slice(&strong[..STRONG_LEN]);

        writer
            .write_all(&entry)
            .map_err(|e| format!("写入签名块失败: {e}"))?;
        sig_md5.update(&entry);
        signature_size += entry.len() as u64;

        if filled < BLOCK_LEN {
            break;
        }
    }

    writer
        .flush()
        .map_err(|e| format!("刷新签名文件失败: {e}"))?;

    let mut source_md5 = [0u8; 16];
    source_md5.copy_from_slice(&src_md5.finalize());
    let mut signature_md5 = [0u8; 16];
    signature_md5.copy_from_slice(&sig_md5.finalize());

    Ok(SignatureResult {
        source_md5,
        signature_md5,
        source_size,
        signature_size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn matches_librsync_net_exact_vectors() {
        let cases: &[(usize, &str)] = &[
            (0, "727301370000080000000020"),
            (
                100,
                "72730137000008000000002031e23e42ffa703a17689971903c37775da997c8f84250740b18e7339c2c7697034e9309e",
            ),
            (
                2048,
                "7273013700000800000000202400f400891b32b78f19840e42af7afbaed216f2d6aab664c4b35c80fe69e13393041852",
            ),
            (
                2049,
                "7273013700000800000000202400f400891b32b78f19840e42af7afbaed216f2d6aab664c4b35c80fe69e1339304185200260026873e4fe9e41e924911bba3ec53ff4782efc8c0f244fb75c879f8a4328d0142ca",
            ),
            (
                5000,
                "7273013700000800000000202400f400891b32b78f19840e42af7afbaed216f2d6aab664c4b35c80fe69e133930418522400f400891b32b78f19840e42af7afbaed216f2d6aab664c4b35c80fe69e1339304185235442f542f479b1f775c66c74528228056e0ba25e7c16d9e3667c910ffac37d84ab19884",
            ),
        ];
        for &(len, expected) in cases {
            let data: Vec<u8> = (0..len).map(|i| ((i * 31 + 7) & 0xFF) as u8).collect();
            let sig = compute_signature_bytes(&data);
            assert_eq!(to_hex(&sig), expected, "mismatch for len={len}");
        }
    }
}
