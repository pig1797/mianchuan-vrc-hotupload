use crate::types::AuthCache;
use base64::Engine;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
};

pub struct AuthStore {
    auth_dir: PathBuf,
}

impl AuthStore {
    pub fn new(auth_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&auth_dir);
        Self { auth_dir }
    }

    pub fn auth_path(&self) -> PathBuf {
        self.auth_dir.join("vrc_auth.json")
    }

    pub fn device_id_path(&self) -> PathBuf {
        self.auth_dir.join("device_id.txt")
    }

    pub fn save(&self, cache: &AuthCache) -> Result<(), String> {
        fs::create_dir_all(&self.auth_dir)
            .map_err(|e| format!("创建认证目录失败 ({}): {e}", self.auth_dir.display()))?;
        let json = serde_json::to_vec(cache).map_err(|e| format!("序列化认证缓存失败: {e}"))?;
        let enc = dpapi_protect(&json)?;
        let text = format!(
            "dpapi:{}",
            base64::engine::general_purpose::STANDARD.encode(enc)
        );
        let p = self.auth_path();
        fs::write(&p, text).map_err(|e| format!("写入认证缓存失败 ({}): {e}", p.display()))
    }

    pub fn load(&self) -> Option<AuthCache> {
        let path = self.auth_path();
        let content = fs::read_to_string(&path).ok()?;
        let b64 = content.trim().strip_prefix("dpapi:")?;
        let enc = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
        let raw = dpapi_unprotect(&enc).ok()?;
        let cache: AuthCache = serde_json::from_slice(&raw).ok()?;
        if cache.auth.is_empty() {
            return None;
        }
        Some(cache)
    }

    pub fn clear(&self) {
        let _ = fs::remove_file(self.auth_path());
    }

    pub fn get_or_create_device_id(&self) -> String {
        let path = self.device_id_path();
        if let Ok(existing) = fs::read_to_string(&path) {
            let t = existing.trim();
            if t.len() == 40 && t.bytes().all(|b| b.is_ascii_hexdigit()) {
                return t.to_ascii_lowercase();
            }
        }
        let mut hasher = Sha256::new();
        hasher.update(uuid::Uuid::new_v4().as_bytes());
        hasher.update(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
                .to_le_bytes(),
        );
        let digest = hasher.finalize();
        let hex: String = digest.iter().take(20).map(|b| format!("{b:02x}")).collect();
        let _ = fs::create_dir_all(&self.auth_dir);
        let _ = fs::write(&path, &hex);
        hex
    }
}

pub fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: plain.len() as u32,
            pbData: plain.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        let ok = CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            0,
            &mut output,
        );
        if ok == 0 || output.pbData.is_null() {
            return Err("Windows DPAPI CryptProtectData 失败".to_string());
        }
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as _);
        Ok(slice)
    }
}

pub fn dpapi_unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: cipher.len() as u32,
            pbData: cipher.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        let ok = CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            0,
            &mut output,
        );
        if ok == 0 || output.pbData.is_null() {
            return Err("Windows DPAPI CryptUnprotectData 失败".to_string());
        }
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as _);
        Ok(slice)
    }
}

fn is_dir_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".write_probe_{}", uuid::Uuid::new_v4().simple()));
    if fs::write(&probe, b"ok").is_ok() {
        let _ = fs::remove_file(&probe);
        true
    } else {
        false
    }
}

pub fn resolve_default_auth_dir(runtime_dir: &Path) -> (PathBuf, bool) {
    if let Ok(override_dir) = std::env::var("HOTUPLOAD_AUTH_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return (PathBuf::from(trimmed), true);
        }
    }
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let p = PathBuf::from(local_app_data)
            .join("Mianchuan.VrcHotUpload")
            .join("auth");
        if is_dir_writable(&p) {
            return (p, false);
        }
    }
    let rt_auth = runtime_dir.join("auth");
    if is_dir_writable(&rt_auth) {
        return (rt_auth, false);
    }
    let tmp_auth = std::env::temp_dir()
        .join("Mianchuan.VrcHotUpload")
        .join("auth");
    let _ = fs::create_dir_all(&tmp_auth);
    (tmp_auth, false)
}
