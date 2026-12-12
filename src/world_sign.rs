use base64::Engine;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const FOOTER_MAGIC: &[u8; 4] = b"VRCF";

pub fn extract_world_signature(path: &Path) -> Result<Option<String>, String> {
    let mut f = File::open(path).map_err(|e| format!("无法打开世界文件读取签名: {e}"))?;
    let file_size = f
        .metadata()
        .map_err(|e| format!("读取文件大小失败: {e}"))?
        .len();
    if file_size < 48 {
        return Ok(None);
    }
    f.seek(SeekFrom::End(-8))
        .map_err(|e| format!("定位 VRCF footer 失败: {e}"))?;
    let mut trailer = [0u8; 8];
    f.read_exact(&mut trailer)
        .map_err(|e| format!("读取 VRCF trailer 失败: {e}"))?;

    if &trailer[4..8] != FOOTER_MAGIC {
        return Ok(None);
    }
    let footer_len = u32::from_le_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]) as u64;
    if footer_len == 0 || footer_len > 4 * 1024 * 1024 || footer_len + 8 > file_size {
        return Ok(None);
    }
    let footer_start = file_size - 8 - footer_len;
    if let Some(body_size) = read_unity_bundle_body_size(&mut f) {
        if body_size > 0 && footer_start < body_size {
            return Ok(None);
        }
    }
    f.seek(SeekFrom::Start(footer_start))
        .map_err(|e| format!("定位 VRCF 内容失败: {e}"))?;
    let mut data = vec![0u8; footer_len as usize];
    f.read_exact(&mut data)
        .map_err(|e| format!("读取 VRCF 内容失败: {e}"))?;
    Ok(parse_signature_from_footer(&data))
}

fn parse_signature_from_footer(data: &[u8]) -> Option<String> {
    let mut pos = 0usize;
    while pos + 6 <= data.len() {
        let type_len = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
        pos += 2;
        if type_len == 0 || type_len > 256 || pos + type_len + 4 > data.len() {
            break;
        }
        let section_type = String::from_utf8_lossy(&data[pos..pos + type_len]).to_string();
        pos += type_len;

        let data_len = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        pos += 4;
        if pos + data_len > data.len() {
            break;
        }
        let section_data = &data[pos..pos + data_len];
        pos += data_len;

        if section_type.eq_ignore_ascii_case("publicKey") {
            return Some(base64::engine::general_purpose::STANDARD.encode(section_data));
        }
        if section_type.eq_ignore_ascii_case("worldSignature")
            || section_type.eq_ignore_ascii_case("signature")
        {
            return Some(String::from_utf8_lossy(section_data).trim().to_string());
        }
    }
    None
}

fn read_unity_bundle_body_size(f: &mut File) -> Option<u64> {
    f.seek(SeekFrom::Start(0)).ok()?;
    let mut magic = [0u8; 8];
    f.read_exact(&mut magic).ok()?;
    if &magic[..7] != b"UnityFS" || magic[7] != 0 {
        return None;
    }
    let mut ver = [0u8; 4];
    f.read_exact(&mut ver).ok()?;
    let version = u32::from_be_bytes(ver);
    if !(6..=9).contains(&version) {
        return None;
    }
    skip_cstring(f)?;
    skip_cstring(f)?;
    let mut sz = [0u8; 8];
    f.read_exact(&mut sz).ok()?;
    Some(u64::from_be_bytes(sz))
}

fn skip_cstring(f: &mut File) -> Option<()> {
    let mut b = [0u8; 1];
    for _ in 0..256 {
        f.read_exact(&mut b).ok()?;
        if b[0] == 0 {
            return Some(());
        }
    }
    None
}
