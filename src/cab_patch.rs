use md4::{Digest, Md4};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

pub struct CabRewriteOutcome {
    pub replacements: usize,
    pub summary: String,
    pub new_cab: String,
}

pub fn md4_hex_lower(input: &str) -> String {
    let digest = Md4::digest(input.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn looks_like_cab_name(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b[0..4].eq_ignore_ascii_case(b"CAB-")
        && b[4..36].iter().all(|c| c.is_ascii_hexdigit())
}

pub fn find_cab_names(bytes: &[u8]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if bytes.len() < 36 {
        return out;
    }
    let mut i = 0;
    while i + 36 <= bytes.len() {
        if (bytes[i] == b'C' || bytes[i] == b'c')
            && (bytes[i + 1] == b'A' || bytes[i + 1] == b'a')
            && (bytes[i + 2] == b'B' || bytes[i + 2] == b'b')
            && bytes[i + 3] == b'-'
            && bytes[i + 4..i + 36].iter().all(|c| c.is_ascii_hexdigit())
        {
            let after_ok = i + 36 == bytes.len() || !bytes[i + 36].is_ascii_hexdigit();
            if after_ok {
                let name = String::from_utf8_lossy(&bytes[i..i + 36]).to_string();
                if seen.insert(name.to_ascii_lowercase()) {
                    out.push(name);
                }
                i += 36;
                continue;
            }
        }
        i += 1;
    }
    out
}

pub fn find_asset_bundle_names(bytes: &[u8]) -> Vec<String> {
    let suffix = b".prefab.unity3d";
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if bytes.len() < suffix.len() {
        return out;
    }
    let mut i = 0;
    while i + suffix.len() <= bytes.len() {
        if bytes[i..i + suffix.len()].eq_ignore_ascii_case(suffix) {
            let mut start = i;
            while start > 0 {
                let c = bytes[start - 1];
                if c >= 0x20 && c <= 0x7E && c != b'"' && c != b'\'' {
                    start -= 1;
                } else {
                    break;
                }
            }
            let mut cand = String::from_utf8_lossy(&bytes[start..i + suffix.len()]).to_string();
            if let Some(pos) = cand.to_ascii_lowercase().find("assets/") {
                cand = cand[pos..].to_string();
            } else if let Some(pos) = cand.to_ascii_lowercase().find("prefab-") {
                cand = cand[pos..].to_string();
            }
            if !cand.is_empty() && seen.insert(cand.to_ascii_lowercase()) {
                out.push(cand);
            }
            i += suffix.len();
        } else {
            i += 1;
        }
    }
    out
}

fn replace_bytes_exact(bytes: &mut [u8], old_text: &str, new_text: &str) -> usize {
    let old_b = old_text.as_bytes();
    let new_b = new_text.as_bytes();
    if old_b.is_empty() || old_b.len() != new_b.len() || bytes.len() < old_b.len() {
        return 0;
    }
    let mut count = 0;
    let mut i = 0;
    while i + old_b.len() <= bytes.len() {
        if bytes[i..i + old_b.len()].eq_ignore_ascii_case(old_b) {
            bytes[i..i + new_b.len()].copy_from_slice(new_b);
            count += 1;
            i += old_b.len();
        } else {
            i += 1;
        }
    }
    count
}

pub fn rewrite_cab_names_in_bytes(
    bytes: &mut [u8],
    explicit_bundle_name: Option<&str>,
    cab_override: Option<&str>,
    randomize_cab: bool,
    preferred_avatar_id: Option<&str>,
) -> Result<CabRewriteOutcome, String> {
    if let Some(ov) = cab_override.map(str::trim).filter(|s| !s.is_empty()) {
        let new_cab = if ov.len() >= 4 && ov[..4].eq_ignore_ascii_case("CAB-") {
            format!("CAB-{}", ov[4..].to_ascii_lowercase())
        } else {
            format!("CAB-{}", ov.to_ascii_lowercase())
        };
        if !looks_like_cab_name(&new_cab) {
            return Err(format!("无效的 CAB 覆盖值: {ov}"));
        }
        let olds = find_cab_names(bytes);
        let mut total = 0;
        for old in &olds {
            total += replace_bytes_exact(bytes, old, &new_cab);
        }
        return Ok(CabRewriteOutcome {
            replacements: total,
            summary: format!("override -> {new_cab} ({total} hits)"),
            new_cab,
        });
    }

    if randomize_cab {
        let olds = find_cab_names(bytes);
        let mut total = 0;
        let mut last_cab = String::new();
        for old in &olds {
            let hex = uuid::Uuid::new_v4().simple().to_string();
            let new_cab = format!("CAB-{hex}");
            total += replace_bytes_exact(bytes, old, &new_cab);
            last_cab = new_cab;
        }
        return Ok(CabRewriteOutcome {
            replacements: total,
            summary: format!("randomized ({} cabs, {total} hits)", olds.len()),
            new_cab: last_cab,
        });
    }

    let bundle_name = if let Some(b) = explicit_bundle_name.filter(|s| !s.is_empty()) {
        b.to_string()
    } else {
        let names = find_asset_bundle_names(bytes);
        let candidates: Vec<String> = if let Some(pref) = preferred_avatar_id.filter(|s| !s.is_empty()) {
            let pl = pref.to_ascii_lowercase();
            names
                .into_iter()
                .filter(|n| n.to_ascii_lowercase().contains(&pl))
                .collect()
        } else {
            names
        };
        if candidates.len() != 1 {
            return Err(format!("AssetBundle 关联不唯一 (matches={})", candidates.len()));
        }
        candidates[0].clone()
    };

    let cab_names = find_cab_names(bytes);
    if cab_names.len() != 1 {
        return Err(format!("CAB 关联不唯一 (names={})", cab_names.len()));
    }

    let lower_bundle = bundle_name.to_ascii_lowercase();
    let new_cab = format!("CAB-{}", md4_hex_lower(&lower_bundle));
    let old_cab = &cab_names[0];
    let count = replace_bytes_exact(bytes, old_cab, &new_cab);
    Ok(CabRewriteOutcome {
        replacements: count,
        summary: format!("{old_cab} -> {new_cab} (from '{lower_bundle}', {count} hits)"),
        new_cab,
    })
}

pub fn rewrite_cab_names_in_file(
    raw_path: &Path,
    explicit_bundle_name: Option<&str>,
    cab_override: Option<&str>,
    randomize_cab: bool,
    preferred_avatar_id: Option<&str>,
) -> Result<CabRewriteOutcome, String> {
    let mut bytes = fs::read(raw_path).map_err(|e| format!("读取 raw bundle 失败: {e}"))?;
    let outcome = rewrite_cab_names_in_bytes(
        &mut bytes,
        explicit_bundle_name,
        cab_override,
        randomize_cab,
        preferred_avatar_id,
    )?;
    fs::write(raw_path, &bytes).map_err(|e| format!("写回 raw bundle 失败: {e}"))?;
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md4_matches_rfc1320() {
        assert_eq!(md4_hex_lower(""), "31d6cfe0d16ae931b73c59d7e0c089c0");
        assert_eq!(md4_hex_lower("abc"), "a448017aaf21d8525fc10ae87aa6729d");
        assert_eq!(
            md4_hex_lower("message digest"),
            "d9130a8164549fe818874806e1c7014b"
        );
    }
}
