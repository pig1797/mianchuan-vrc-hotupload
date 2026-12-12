use crate::auth_store::AuthStore;
use crate::redact::{protect_diagnostic_text, protect_diagnostic_url};
use crate::rsync_sig;
use crate::types::{AuthCache, LoginResult, VrcaFileEntry};
use base64::Engine;
use chrono::Utc;
use reqwest::blocking::{Body, Client};
use reqwest::header::{
    HeaderMap, HeaderName, HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE, COOKIE, USER_AGENT,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const API_BASE_URL: &str = "https://api.vrchat.cloud/api/1/";
pub const API_USER_AGENT: &str = "VRC.Core.BestHTTP";
pub const UPLOAD_USER_AGENT: &str = "VrcaUploader/1.0";
pub const SDK_VERSION: &str = "3.10.4";
pub const DEFAULT_UNITY_VERSION: &str = "2022.3.22f1";
pub const PLATFORM_PC: &str = "standalonewindows";
pub const PLATFORM_ANDROID: &str = "android";
const MAX_RETRY_ATTEMPTS: usize = 8;

#[derive(Debug, Clone)]
pub struct HttpResp {
    pub status: u16,
    pub headers: HeaderMap,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct FileSecurityInfo {
    pub file_id: String,
    pub version: i32,
    pub file_status: String,
    pub signature_status: String,
    pub security_status_code: i32,
    pub security_analysis: String,
    pub security_message: String,
}

#[derive(Debug, Clone)]
pub struct WorldRecordPayload {
    pub world_id: String,
    pub update_existing: bool,
    pub name: String,
    pub description: String,
    pub asset_url: String,
    pub image_url: String,
    pub tags: Vec<Value>,
    pub release_status: String,
    pub platform: String,
    pub unity_version: String,
    pub capacity: i64,
    pub recommended_capacity: i64,
    pub world_signature: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ExistingWorldMeta {
    pub world_id: String,
    pub author_id: String,
    pub name: String,
    pub description: String,
    pub release_status: String,
    pub capacity: i64,
    pub recommended_capacity: i64,
    pub tags: Vec<Value>,
}

struct CancelableReader<R: Read> {
    inner: R,
    cancelled: Option<Arc<AtomicBool>>,
    progress_total: Option<Arc<AtomicU64>>,
    file_size: u64,
    on_progress: Option<Arc<dyn Fn(u64, u64) + Send + Sync>>,
}

impl<R: Read> Read for CancelableReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if let Some(c) = &self.cancelled {
            if c.load(Ordering::Relaxed) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "上传任务已停止。",
                ));
            }
        }
        let n = self.inner.read(buf)?;
        if n > 0 {
            if let Some(counter) = &self.progress_total {
                let done = counter.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
                if let Some(cb) = &self.on_progress {
                    cb(done.min(self.file_size), self.file_size);
                }
            }
        }
        Ok(n)
    }
}

pub struct VrcApiClient {
    api_client: Client,
    transfer_client: Client,
    auth_store: AuthStore,
    pending_login_cookies: Mutex<HashMap<String, String>>,
    unity_version: Mutex<String>,
    platform: Mutex<String>,
}

impl VrcApiClient {
    pub fn new(auth_store: AuthStore) -> Result<Self, String> {
        let api_client = Client::builder()
            .timeout(Duration::from_secs(60))
            .connect_timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| format!("初始化 HTTP 客户端失败: {e}"))?;
        let transfer_client = Client::builder()
            .timeout(Duration::from_secs(3600))
            .connect_timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("初始化传输客户端失败: {e}"))?;
        Ok(Self {
            api_client,
            transfer_client,
            auth_store,
            pending_login_cookies: Mutex::new(HashMap::new()),
            unity_version: Mutex::new(DEFAULT_UNITY_VERSION.to_string()),
            platform: Mutex::new(PLATFORM_PC.to_string()),
        })
    }

    pub fn set_context(&self, unity_version: &str, platform: &str) {
        if !unity_version.trim().is_empty() {
            if let Ok(mut g) = self.unity_version.lock() {
                *g = unity_version.trim().to_string();
            }
        }
        if !platform.trim().is_empty() {
            if let Ok(mut g) = self.platform.lock() {
                *g = platform.trim().to_string();
            }
        }
    }

    fn active_unity_version(&self) -> String {
        self.unity_version
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| DEFAULT_UNITY_VERSION.to_string())
    }

    fn active_platform(&self) -> String {
        self.platform
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| PLATFORM_PC.to_string())
    }

    pub fn has_cached_login(&self) -> bool {
        self.auth_store.load().is_some()
    }

    pub fn cached_auth(&self) -> Option<AuthCache> {
        self.auth_store.load()
    }

    pub fn logout(&self) {
        self.auth_store.clear();
        if let Ok(mut g) = self.pending_login_cookies.lock() {
            g.clear();
        }
    }

    fn load_cookies(&self) -> Result<HashMap<String, String>, String> {
        let cache = self
            .auth_store
            .load()
            .ok_or_else(|| "未登录或登录已过期，请先登录。".to_string())?;
        let mut map = HashMap::new();
        if !cache.auth.is_empty() {
            map.insert("auth".to_string(), cache.auth);
        }
        if !cache.two_factor_auth.is_empty() {
            map.insert("twoFactorAuth".to_string(), cache.two_factor_auth);
        }
        Ok(map)
    }

    fn build_cookie_header(cookies: &HashMap<String, String>) -> String {
        cookies
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn apply_set_cookies(headers: &HeaderMap, cookies: &mut HashMap<String, String>) -> bool {
        let mut changed = false;
        for val in headers.get_all(reqwest::header::SET_COOKIE) {
            let Ok(s) = val.to_str() else { continue };
            let first = s.split(';').next().unwrap_or("").trim();
            if let Some((k, v)) = first.split_once('=') {
                let key = k.trim();
                let value = v.trim();
                if (key.eq_ignore_ascii_case("auth") || key.eq_ignore_ascii_case("twoFactorAuth"))
                    && !value.is_empty()
                {
                    let norm_key = if key.eq_ignore_ascii_case("auth") {
                        "auth".to_string()
                    } else {
                        "twoFactorAuth".to_string()
                    };
                    if cookies.get(&norm_key).map(|x| x.as_str()) != Some(value) {
                        cookies.insert(norm_key, value.to_string());
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    fn persist_updated_cookies(&self, cookies: &HashMap<String, String>) {
        if let Some(mut cache) = self.auth_store.load() {
            let mut dirty = false;
            if let Some(a) = cookies.get("auth") {
                if !a.is_empty() && cache.auth != *a {
                    cache.auth = a.clone();
                    dirty = true;
                }
            }
            if let Some(t) = cookies.get("twoFactorAuth") {
                if !t.is_empty() && cache.two_factor_auth != *t {
                    cache.two_factor_auth = t.clone();
                    dirty = true;
                }
            }
            if dirty {
                cache.saved_at_utc = Utc::now().to_rfc3339();
                let _ = self.auth_store.save(&cache);
            }
        }
    }

    fn build_api_headers(
        &self,
        cookies: Option<&HashMap<String, String>>,
        authorization: Option<&str>,
    ) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(ACCEPT, HeaderValue::from_static("application/json"));
        h.insert(USER_AGENT, HeaderValue::from_static(API_USER_AGENT));
        if let Ok(v) = HeaderValue::from_str(&self.auth_store.get_or_create_device_id()) {
            h.insert(HeaderName::from_static("x-macaddress"), v);
        }
        h.insert(
            HeaderName::from_static("x-sdk-version"),
            HeaderValue::from_static(SDK_VERSION),
        );
        if let Ok(v) = HeaderValue::from_str(&self.active_platform()) {
            h.insert(HeaderName::from_static("x-platform"), v);
        }
        if let Ok(v) = HeaderValue::from_str(&self.active_unity_version()) {
            h.insert(HeaderName::from_static("x-unity-version"), v);
        }
        if let Some(c) = cookies {
            let cookie_str = Self::build_cookie_header(c);
            if !cookie_str.is_empty() {
                if let Ok(v) = HeaderValue::from_str(&cookie_str) {
                    h.insert(COOKIE, v);
                }
            }
        }
        if let Some(auth) = authorization {
            if let Ok(v) = HeaderValue::from_str(auth) {
                h.insert(AUTHORIZATION, v);
            }
        }
        h
    }

    pub fn send_api(
        &self,
        method: &str,
        endpoint: &str,
        cookies: &mut HashMap<String, String>,
        body: Option<&Value>,
        authorization: Option<&str>,
        cancelled: Option<&AtomicBool>,
        on_log: Option<&(dyn Fn(&str) + Sync)>,
    ) -> Result<HttpResp, String> {
        check_cancelled(cancelled)?;
        let url = if endpoint.starts_with("https://") || endpoint.starts_with("http://") {
            endpoint.to_string()
        } else {
            format!("{API_BASE_URL}{}", endpoint.trim_start_matches('/'))
        };
        let headers = self.build_api_headers(Some(cookies), authorization);
        let req_method = reqwest::Method::from_bytes(method.as_bytes())
            .map_err(|e| format!("无效 HTTP 方法 {method}: {e}"))?;
        let started = Instant::now();
        let mut req = self.api_client.request(req_method, &url).headers(headers);
        if let Some(val) = body {
            req = req.json(val);
        }
        let resp = req.send().map_err(|e| {
            let safe = protect_diagnostic_url(&url);
            let msg = format!(
                "[HTTP_EXCEPTION] {method} {safe} elapsedMs={} {e}",
                started.elapsed().as_millis()
            );
            if let Some(log) = on_log {
                log(&msg);
            }
            format!("网络请求失败 ({method} {safe}): {e}")
        })?;
        let status = resp.status().as_u16();
        let resp_headers = resp.headers().clone();
        let text = resp.text().unwrap_or_default();
        if Self::apply_set_cookies(&resp_headers, cookies) {
            self.persist_updated_cookies(cookies);
        }
        if let Some(log) = on_log {
            if status >= 400 {
                log(&format!(
                    "[API_HTTP] {method} {} -> HTTP {status} ({}ms) body={}",
                    protect_diagnostic_url(&url),
                    started.elapsed().as_millis(),
                    compact_text(&protect_diagnostic_text(&text), 300)
                ));
            }
        }
        Ok(HttpResp {
            status,
            headers: resp_headers,
            text,
        })
    }

    // =========================================================================
    //  Authentication (Password + 2FA + Session)
    // =========================================================================

    pub fn login_start(&self, username: &str, password: &str) -> Result<LoginResult, String> {
        let raw = format!("{username}:{password}");
        let basic = format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(raw.as_bytes())
        );
        let mut cookies = HashMap::new();
        let resp = self.send_api(
            "GET",
            "auth/user",
            &mut cookies,
            None,
            Some(&basic),
            None,
            None,
        )?;
        if resp.status == 429 {
            let retry = resp
                .headers
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .trim();
            let msg = if retry.is_empty() {
                "VRChat 暂时限制了登录请求 (HTTP 429)，请等待几分钟后只重试一次，不要连续点击登录。"
                    .to_string()
            } else {
                format!("VRChat 暂时限制了登录请求 (HTTP 429)，请等待 {retry} 秒后只重试一次。")
            };
            return Ok(LoginResult {
                success: false,
                needs_2fa: false,
                two_factor_type: String::new(),
                display_name: String::new(),
                user_id: String::new(),
                error: msg,
            });
        }
        let parsed: Value = serde_json::from_str(&resp.text).unwrap_or(Value::Null);
        let req_2fa = detect_2fa_type(&parsed, &resp.text);
        if !req_2fa.is_empty() {
            if let Ok(mut g) = self.pending_login_cookies.lock() {
                *g = cookies;
            }
            return Ok(LoginResult {
                success: false,
                needs_2fa: true,
                two_factor_type: req_2fa,
                display_name: String::new(),
                user_id: String::new(),
                error: String::new(),
            });
        }
        if resp.status < 200 || resp.status >= 300 {
            return Ok(LoginResult {
                success: false,
                needs_2fa: false,
                two_factor_type: String::new(),
                display_name: String::new(),
                user_id: String::new(),
                error: format!(
                    "登录失败 (HTTP {}): {}",
                    resp.status,
                    compact_text(&protect_diagnostic_text(&resp.text), 220)
                ),
            });
        }
        self.finish_login(username, &parsed, &cookies)
    }

    pub fn login_verify_2fa(
        &self,
        username: &str,
        code: &str,
        two_factor_type: &str,
    ) -> Result<LoginResult, String> {
        let mut cookies = self
            .pending_login_cookies
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        if cookies.is_empty() {
            return Ok(LoginResult {
                success: false,
                needs_2fa: false,
                two_factor_type: String::new(),
                display_name: String::new(),
                user_id: String::new(),
                error: "登录会话不存在，请重新输入账号密码登录。".to_string(),
            });
        }
        let endpoint = if two_factor_type.eq_ignore_ascii_case("email") {
            "auth/twofactorauth/emailotp/verify"
        } else {
            "auth/twofactorauth/totp/verify"
        };
        let body = json!({ "code": code.trim() });
        let verify = self.send_api("POST", endpoint, &mut cookies, Some(&body), None, None, None)?;
        if verify.status < 200 || verify.status >= 300 {
            return Ok(LoginResult {
                success: false,
                needs_2fa: true,
                two_factor_type: two_factor_type.to_string(),
                display_name: String::new(),
                user_id: String::new(),
                error: format!(
                    "2FA 验证失败 (HTTP {}): {}",
                    verify.status,
                    compact_text(&verify.text, 180)
                ),
            });
        }
        let recheck = self.send_api("GET", "auth/user", &mut cookies, None, None, None, None)?;
        if recheck.status < 200 || recheck.status >= 300 {
            return Err(format!("验证通过但获取用户信息失败: HTTP {}", recheck.status));
        }
        let parsed: Value = serde_json::from_str(&recheck.text).unwrap_or(Value::Null);
        if let Ok(mut g) = self.pending_login_cookies.lock() {
            g.clear();
        }
        self.finish_login(username, &parsed, &cookies)
    }

    fn finish_login(
        &self,
        username: &str,
        user_json: &Value,
        cookies: &HashMap<String, String>,
    ) -> Result<LoginResult, String> {
        let auth = cookies.get("auth").cloned().unwrap_or_default();
        if auth.is_empty() {
            return Ok(LoginResult {
                success: false,
                needs_2fa: false,
                two_factor_type: String::new(),
                display_name: String::new(),
                user_id: String::new(),
                error: "登录后未取得 auth cookie。".to_string(),
            });
        }
        let display_name = json_str(user_json, "displayName");
        let user_id = json_str(user_json, "id");
        let cache = AuthCache {
            username: username.to_string(),
            display_name: display_name.clone(),
            user_id: user_id.clone(),
            auth,
            two_factor_auth: cookies.get("twoFactorAuth").cloned().unwrap_or_default(),
            device_id: self.auth_store.get_or_create_device_id(),
            saved_at_utc: Utc::now().to_rfc3339(),
        };
        self.auth_store.save(&cache)?;
        Ok(LoginResult {
            success: true,
            needs_2fa: false,
            two_factor_type: String::new(),
            display_name,
            user_id,
            error: String::new(),
        })
    }

    pub fn who_am_i(&self) -> Result<Option<(String, String)>, String> {
        let Ok(mut cookies) = self.load_cookies() else {
            return Ok(None);
        };
        let resp = self.send_api("GET", "auth/user", &mut cookies, None, None, None, None)?;
        if resp.status == 401 || resp.status == 403 {
            return Ok(None);
        }
        ensure_success(&resp, "auth/user")?;
        let v: Value = serde_json::from_str(&resp.text).unwrap_or(Value::Null);
        let display = json_str(&v, "displayName");
        let id = json_str(&v, "id");
        if id.is_empty() {
            return Ok(None);
        }
        Ok(Some((display, id)))
    }

    // =========================================================================
    //  VRChat File Upload Protocol (Simple + Parallel Multipart + Resume)
    // =========================================================================

    pub fn check_file_complete(
        &self,
        file_id: &str,
        cancelled: Option<&AtomicBool>,
        on_log: &(dyn Fn(&str) + Sync),
    ) -> Result<Option<String>, String> {
        let mut cookies = self.load_cookies()?;
        let resp = self.send_api(
            "GET",
            &format!("file/{file_id}"),
            &mut cookies,
            None,
            None,
            cancelled,
            Some(on_log),
        )?;
        if resp.status == 404 || resp.status < 200 || resp.status >= 300 {
            return Ok(None);
        }
        let val: Value = serde_json::from_str(&resp.text).unwrap_or(Value::Null);
        let Some(latest) = latest_version_entry(&val) else {
            return Ok(None);
        };
        let f_status = json_str(latest.get("file").unwrap_or(&Value::Null), "status");
        let s_status = json_str(latest.get("signature").unwrap_or(&Value::Null), "status");
        let url = json_str(latest.get("file").unwrap_or(&Value::Null), "url");
        if !url.is_empty()
            && f_status.eq_ignore_ascii_case("complete")
            && s_status.eq_ignore_ascii_case("complete")
        {
            Ok(Some(url))
        } else {
            Ok(None)
        }
    }

    pub fn upload_file(
        &self,
        file_path: &Path,
        friendly_name: &str,
        cancelled: Option<Arc<AtomicBool>>,
        on_log: &(dyn Fn(&str) + Sync),
        on_progress: Option<Arc<dyn Fn(u64, u64) + Send + Sync>>,
    ) -> Result<(String, String), String> {
        let cancel_ref = cancelled.as_deref();
        check_cancelled(cancel_ref)?;
        let mut cookies = self.load_cookies()?;
        let ext = file_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{}", e.to_ascii_lowercase()))
            .unwrap_or_default();
        let mime_type = mime_type_for_ext(&ext);

        on_log(&format!("[FILE] 创建文件记录: {friendly_name}"));
        let create_body = json!({
            "name": friendly_name,
            "mimeType": mime_type,
            "extension": ext,
        });
        let create_resp = self.send_api(
            "POST",
            "file",
            &mut cookies,
            Some(&create_body),
            None,
            cancel_ref,
            Some(on_log),
        )?;
        ensure_success(&create_resp, "POST file")?;
        let current_file: Value = serde_json::from_str(&create_resp.text)
            .map_err(|e| format!("解析 file JSON 失败: {e}"))?;
        let file_id = json_str(&current_file, "id");
        if file_id.is_empty() {
            return Err("file 响应未包含 id。".to_string());
        }

        let sig_path =
            std::env::temp_dir().join(format!("vrca_sig_{}.sig", uuid::Uuid::new_v4().simple()));
        let sig_res = rsync_sig::generate_signature_file(file_path, &sig_path, cancel_ref)?;
        let cleanup_sig = || {
            let _ = fs::remove_file(&sig_path);
        };

        let file_md5_b64 = base64::engine::general_purpose::STANDARD.encode(sig_res.source_md5);
        let sig_md5_b64 = base64::engine::general_purpose::STANDARD.encode(sig_res.signature_md5);

        let version_body = json!({
            "signatureMd5": sig_md5_b64,
            "signatureSizeInBytes": sig_res.signature_size,
            "fileMd5": file_md5_b64,
            "fileSizeInBytes": sig_res.source_size,
        });
        let ver_resp = match self.send_api(
            "POST",
            &format!("file/{file_id}"),
            &mut cookies,
            Some(&version_body),
            None,
            cancel_ref,
            Some(on_log),
        ) {
            Ok(r) => r,
            Err(e) => {
                cleanup_sig();
                return Err(e);
            }
        };
        if let Err(e) = ensure_success(&ver_resp, &format!("POST file/{file_id}")) {
            cleanup_sig();
            return Err(e);
        }
        let ver_json: Value = serde_json::from_str(&ver_resp.text).unwrap_or(Value::Null);
        let latest = match latest_version_entry(&ver_json) {
            Some(v) => v,
            None => {
                cleanup_sig();
                return Err("file 响应未包含 versions。".to_string());
            }
        };
        let version_num = latest
            .get("version")
            .and_then(|v| v.as_i64())
            .unwrap_or(1) as i32;
        let file_desc = latest.get("file").unwrap_or(&Value::Null);
        let sig_desc = latest.get("signature").unwrap_or(&Value::Null);

        on_log(&format!(
            "[FILE] 上传主文件 ({:.1} MiB)...",
            sig_res.source_size as f64 / 1048576.0
        ));
        if let Err(e) = self.upload_descriptor(
            file_path,
            "file",
            &file_id,
            version_num,
            file_desc,
            mime_type,
            &sig_res.source_md5,
            &mut cookies,
            cancelled.clone(),
            on_log,
            on_progress,
        ) {
            cleanup_sig();
            return Err(e);
        }

        on_log("[FILE] 上传 librsync 签名...");
        if let Err(e) = self.upload_descriptor(
            &sig_path,
            "signature",
            &file_id,
            version_num,
            sig_desc,
            mime_type_for_ext(".sig"),
            &sig_res.signature_md5,
            &mut cookies,
            cancelled.clone(),
            on_log,
            None,
        ) {
            cleanup_sig();
            return Err(e);
        }
        cleanup_sig();

        let url = self.wait_for_file_url(&file_id, &mut cookies, cancel_ref, on_log)?;
        Ok((file_id, url))
    }

    #[allow(clippy::too_many_arguments)]
    fn upload_descriptor(
        &self,
        path: &Path,
        upload_type: &str,
        file_id: &str,
        version_num: i32,
        desc: &Value,
        mime_type: &str,
        md5_bytes: &[u8; 16],
        cookies: &mut HashMap<String, String>,
        cancelled: Option<Arc<AtomicBool>>,
        on_log: &(dyn Fn(&str) + Sync),
        on_progress: Option<Arc<dyn Fn(u64, u64) + Send + Sync>>,
    ) -> Result<(), String> {
        let status = json_str(desc, "status");
        let category = json_str(desc, "category");
        if !status.eq_ignore_ascii_case("waiting") {
            return Err(format!("{upload_type} 上传状态非 waiting: {status}"));
        }
        if category.eq_ignore_ascii_case("simple") {
            self.upload_simple(
                path,
                upload_type,
                file_id,
                version_num,
                mime_type,
                md5_bytes,
                cookies,
                cancelled,
                on_log,
                on_progress,
            )
        } else {
            self.upload_multipart(
                path,
                upload_type,
                file_id,
                version_num,
                cookies,
                cancelled,
                on_log,
                on_progress,
            )
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn upload_simple(
        &self,
        path: &Path,
        upload_type: &str,
        file_id: &str,
        version_num: i32,
        mime_type: &str,
        md5_bytes: &[u8; 16],
        cookies: &mut HashMap<String, String>,
        cancelled: Option<Arc<AtomicBool>>,
        on_log: &(dyn Fn(&str) + Sync),
        on_progress: Option<Arc<dyn Fn(u64, u64) + Send + Sync>>,
    ) -> Result<(), String> {
        let cancel_ref = cancelled.as_deref();
        let start_ep = format!("file/{file_id}/{version_num}/{upload_type}/start");
        let start_resp =
            self.send_api("PUT", &start_ep, cookies, None, None, cancel_ref, Some(on_log))?;
        ensure_success(&start_resp, &start_ep)?;
        let start_json: Value = serde_json::from_str(&start_resp.text).unwrap_or(Value::Null);
        let upload_url = json_str(&start_json, "url");
        if upload_url.is_empty() {
            return Err(format!("{upload_type}/start 未返回上传 URL。"));
        }
        let file_size = fs::metadata(path)
            .map_err(|e| format!("无法读取上传文件大小: {e}"))?
            .len();
        let md5_b64 = base64::engine::general_purpose::STANDARD.encode(md5_bytes);
        with_retry(&format!("simple {upload_type}"), cancel_ref, on_log, || {
            let f = File::open(path).map_err(|e| format!("打开上传文件失败: {e}"))?;
            let counter = Arc::new(AtomicU64::new(0));
            let reader = CancelableReader {
                inner: f,
                cancelled: cancelled.clone(),
                progress_total: Some(counter),
                file_size,
                on_progress: on_progress.clone(),
            };
            let resp = self.put_presigned_body(
                &upload_url,
                Body::sized(reader, file_size),
                Some(mime_type),
                Some(&md5_b64),
                cookies,
            )?;
            if is_transient_status(resp.status) {
                return Err(format!("HTTP {} (transient)", resp.status));
            }
            ensure_success(&resp, &format!("PUT simple {upload_type}"))?;
            Ok(())
        })?;

        let finish_ep = format!("file/{file_id}/{version_num}/{upload_type}/finish");
        let finish_resp =
            self.send_api("PUT", &finish_ep, cookies, None, None, cancel_ref, Some(on_log))?;
        ensure_success(&finish_resp, &finish_ep)?;
        on_log(&format!("[FILE] {upload_type} 简单上传完成。"));
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn upload_multipart(
        &self,
        path: &Path,
        upload_type: &str,
        file_id: &str,
        version_num: i32,
        cookies: &mut HashMap<String, String>,
        cancelled: Option<Arc<AtomicBool>>,
        on_log: &(dyn Fn(&str) + Sync),
        on_progress: Option<Arc<dyn Fn(u64, u64) + Send + Sync>>,
    ) -> Result<(), String> {
        let cancel_ref = cancelled.as_deref();
        let file_size = fs::metadata(path)
            .map_err(|e| format!("无法读取分片上传文件大小: {e}"))?
            .len();
        let part_size = choose_multipart_part_size(file_size);
        let max_parallel = choose_parallel_parts();

        let status_ep = format!("file/{file_id}/{version_num}/{upload_type}/status");
        let status_resp =
            self.send_api("GET", &status_ep, cookies, None, None, cancel_ref, Some(on_log))?;
        ensure_success(&status_resp, &status_ep)?;
        let status_json: Value = serde_json::from_str(&status_resp.text).unwrap_or(Value::Null);
        let next_part = status_json
            .get("nextPartNumber")
            .and_then(|v| v.as_u64())
            .unwrap_or(1)
            .max(1) as usize;
        let parts = ((file_size + part_size as u64 - 1) / part_size as u64).max(1) as usize;

        let mut etags_by_part: Vec<Option<String>> = vec![None; parts + 1];
        if let Some(arr) = status_json.get("etags").and_then(|v| v.as_array()) {
            for (idx, item) in arr.iter().enumerate() {
                if idx + 1 < etags_by_part.len() {
                    if let Some(s) = item.as_str() {
                        if !s.is_empty() {
                            etags_by_part[idx + 1] = Some(s.trim_matches('"').to_string());
                        }
                    }
                }
            }
        }

        on_log(&format!(
            "[FILE] {upload_type} 分块大小 {:.1} MiB，共 {parts} 片，并行 {max_parallel} 片 (起始片 {next_part})。",
            part_size as f64 / 1048576.0
        ));

        let uploaded_bytes = Arc::new(AtomicU64::new(
            ((next_part - 1) as u64 * part_size as u64).min(file_size),
        ));
        let cookies_snapshot = cookies.clone();
        let mut part_num = next_part;
        while part_num <= parts {
            check_cancelled(cancel_ref)?;
            let batch_end = (part_num + max_parallel - 1).min(parts);
            let batch: Vec<usize> = (part_num..=batch_end).collect();
            part_num = batch_end + 1;

            let batch_results: Mutex<Vec<(usize, Result<String, String>)>> = Mutex::new(Vec::new());
            thread::scope(|s| {
                for current_part in batch {
                    let cookies_clone = cookies_snapshot.clone();
                    let cancelled_clone = cancelled.clone();
                    let uploaded_clone = uploaded_bytes.clone();
                    let on_progress_clone = on_progress.clone();
                    let res_ref = &batch_results;
                    s.spawn(move || {
                        let r = self.upload_multipart_part(
                            path,
                            upload_type,
                            file_id,
                            version_num,
                            current_part,
                            parts,
                            part_size,
                            file_size,
                            cookies_clone,
                            cancelled_clone,
                            uploaded_clone,
                            on_log,
                            on_progress_clone,
                        );
                        if let Ok(mut g) = res_ref.lock() {
                            g.push((current_part, r));
                        }
                    });
                }
            });

            check_cancelled(cancel_ref)?;
            let results = batch_results.into_inner().unwrap_or_default();
            for (p, r) in results {
                match r {
                    Ok(etag) => etags_by_part[p] = Some(etag),
                    Err(e) => return Err(format!("{upload_type} part {p}/{parts} 上传失败: {e}")),
                }
            }
        }

        let mut final_etags = Vec::with_capacity(parts);
        for i in 1..=parts {
            match &etags_by_part[i] {
                Some(e) if !e.is_empty() => final_etags.push(Value::String(e.clone())),
                _ => return Err(format!("{upload_type} part {i}/{parts} 缺少 ETag。")),
            }
        }
        let finish_ep = format!("file/{file_id}/{version_num}/{upload_type}/finish");
        let finish_body = json!({ "etags": final_etags });
        let finish_resp = self.send_api(
            "PUT",
            &finish_ep,
            cookies,
            Some(&finish_body),
            None,
            cancel_ref,
            Some(on_log),
        )?;
        ensure_success(&finish_resp, &finish_ep)?;
        on_log(&format!("[FILE] {upload_type} 分块上传完成。"));
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn upload_multipart_part(
        &self,
        path: &Path,
        upload_type: &str,
        file_id: &str,
        version_num: i32,
        part_num: usize,
        parts: usize,
        part_size: usize,
        file_size: u64,
        mut cookies: HashMap<String, String>,
        cancelled: Option<Arc<AtomicBool>>,
        uploaded_bytes: Arc<AtomicU64>,
        on_log: &(dyn Fn(&str) + Sync),
        on_progress: Option<Arc<dyn Fn(u64, u64) + Send + Sync>>,
    ) -> Result<String, String> {
        let cancel_ref = cancelled.as_deref();
        check_cancelled(cancel_ref)?;
        let offset = (part_num as u64 - 1) * part_size as u64;
        let len = if part_num < parts {
            part_size as u64
        } else {
            file_size - offset
        };
        on_log(&format!("[FILE] 上传 {upload_type} part {part_num}/{parts}..."));
        let start_ep =
            format!("file/{file_id}/{version_num}/{upload_type}/start?partNumber={part_num}");
        let start_resp =
            self.send_api("PUT", &start_ep, &mut cookies, None, None, cancel_ref, Some(on_log))?;
        ensure_success(&start_resp, &start_ep)?;
        let start_json: Value = serde_json::from_str(&start_resp.text).unwrap_or(Value::Null);
        let upload_url = json_str(&start_json, "url");
        if upload_url.is_empty() {
            return Err("multipart start 未返回上传 URL。".to_string());
        }
        let etag = with_retry(&format!("{upload_type} part {part_num}"), cancel_ref, on_log, || {
            let mut f = File::open(path).map_err(|e| format!("打开分片源文件失败: {e}"))?;
            f.seek(SeekFrom::Start(offset))
                .map_err(|e| format!("分片 seek 失败: {e}"))?;
            let limited = f.take(len);
            let part_counter = Arc::new(AtomicU64::new(0));
            let part_cb: Option<Arc<dyn Fn(u64, u64) + Send + Sync>> = on_progress.as_ref().map(|cb| {
                let cb = cb.clone();
                let global = uploaded_bytes.clone();
                let prev = Arc::new(AtomicU64::new(0));
                Arc::new(move |part_done: u64, _part_len: u64| {
                    let old = prev.swap(part_done, Ordering::Relaxed);
                    let delta = part_done.saturating_sub(old);
                    if delta > 0 {
                        let total = global.fetch_add(delta, Ordering::Relaxed) + delta;
                        cb(total.min(file_size), file_size);
                    }
                }) as Arc<dyn Fn(u64, u64) + Send + Sync>
            });
            let reader = CancelableReader {
                inner: limited,
                cancelled: cancelled.clone(),
                progress_total: Some(part_counter),
                file_size: len,
                on_progress: part_cb,
            };
            let resp = self.put_presigned_body(
                &upload_url,
                Body::sized(reader, len),
                None,
                None,
                &cookies,
            )?;
            if is_transient_status(resp.status) {
                return Err(format!("HTTP {} (transient)", resp.status));
            }
            ensure_success(&resp, &format!("PUT part {part_num}"))?;
            let tag = resp
                .headers
                .get("etag")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .trim_matches(|c| c == '"' || c == '\'')
                .to_string();
            if tag.is_empty() {
                return Err("multipart part 未返回 ETag。".to_string());
            }
            Ok(tag)
        })?;
        Ok(etag)
    }

    fn put_presigned_body(
        &self,
        url: &str,
        body: Body,
        content_type: Option<&str>,
        content_md5_b64: Option<&str>,
        cookies: &HashMap<String, String>,
    ) -> Result<HttpResp, String> {
        let mut headers = if is_vrchat_host(url) {
            self.build_api_headers(Some(cookies), None)
        } else {
            let mut h = HeaderMap::new();
            h.insert(USER_AGENT, HeaderValue::from_static(UPLOAD_USER_AGENT));
            h
        };
        if let Some(ct) = content_type {
            if let Ok(v) = HeaderValue::from_str(ct) {
                headers.insert(CONTENT_TYPE, v);
            }
        }
        if let Some(md5) = content_md5_b64 {
            if let Ok(v) = HeaderValue::from_str(md5) {
                headers.insert(HeaderName::from_static("content-md5"), v);
            }
        }
        let resp = self
            .transfer_client
            .put(url)
            .headers(headers)
            .body(body)
            .send()
            .map_err(|e| format!("PUT {} 失败: {e}", protect_diagnostic_url(url)))?;
        let status = resp.status().as_u16();
        let resp_headers = resp.headers().clone();
        let text = resp.text().unwrap_or_default();
        Ok(HttpResp {
            status,
            headers: resp_headers,
            text,
        })
    }

    fn wait_for_file_url(
        &self,
        file_id: &str,
        cookies: &mut HashMap<String, String>,
        cancelled: Option<&AtomicBool>,
        on_log: &(dyn Fn(&str) + Sync),
    ) -> Result<String, String> {
        let mut last_file_status = String::new();
        let mut last_sig_status = String::new();
        let mut last_url = String::new();
        for attempt in 0..100 {
            check_cancelled(cancelled)?;
            let resp = with_retry("file completion status", cancelled, on_log, || {
                let r = self.send_api(
                    "GET",
                    &format!("file/{file_id}"),
                    cookies,
                    None,
                    None,
                    cancelled,
                    Some(on_log),
                )?;
                if is_transient_status(r.status) {
                    return Err(format!("HTTP {} (transient)", r.status));
                }
                Ok(r)
            })?;
            ensure_success(&resp, &format!("GET file/{file_id}"))?;
            let val: Value = serde_json::from_str(&resp.text).unwrap_or(Value::Null);
            if let Some(latest) = latest_version_entry(&val) {
                let fd = latest.get("file").unwrap_or(&Value::Null);
                let sd = latest.get("signature").unwrap_or(&Value::Null);
                last_url = json_str(fd, "url");
                last_file_status = json_str(fd, "status");
                last_sig_status = json_str(sd, "status");
                if !last_url.is_empty()
                    && last_file_status.eq_ignore_ascii_case("complete")
                    && last_sig_status.eq_ignore_ascii_case("complete")
                {
                    return Ok(last_url);
                }
                if is_terminal_file_status(&last_file_status)
                    || is_terminal_file_status(&last_sig_status)
                {
                    return Err(format!(
                        "上传文件处理失败: file={last_file_status}, signature={last_sig_status}"
                    ));
                }
                on_log(&format!(
                    "[FILE] 等待服务器处理... file={last_file_status}, signature={last_sig_status}"
                ));
            }
            let delay_ms = if attempt < 3 {
                800
            } else if attempt < 6 {
                1500
            } else {
                3000
            };
            sleep_cancelable(delay_ms, cancelled)?;
        }
        Err(format!(
            "等待文件处理超时: file={last_file_status}, signature={last_sig_status}, urlPresent={}",
            !last_url.is_empty()
        ))
    }

    // =========================================================================
    //  Avatar API & Fixed Rollback
    // =========================================================================

    pub fn create_avatar_record(
        &self,
        name: &str,
        description: &str,
        release_status: &str,
        unity_version: &str,
        cancelled: Option<&AtomicBool>,
        on_log: &(dyn Fn(&str) + Sync),
    ) -> Result<String, String> {
        let mut cookies = self.load_cookies()?;
        let body = json!({
            "name": name,
            "description": description,
            "tags": [],
            "releaseStatus": release_status,
            "platform": PLATFORM_PC,
            "unityVersion": unity_version,
            "assetVersion": 1,
        });
        let resp = self.send_api(
            "POST",
            "avatars",
            &mut cookies,
            Some(&body),
            None,
            cancelled,
            Some(on_log),
        )?;
        ensure_success(&resp, "POST avatars")?;
        let val: Value = serde_json::from_str(&resp.text).unwrap_or(Value::Null);
        let id = json_str(&val, "id");
        if id.is_empty() {
            return Err("avatars 响应未包含 id。".to_string());
        }
        Ok(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_avatar_record(
        &self,
        avatar_id: &str,
        name: &str,
        description: &str,
        release_status: &str,
        bundle_url: &str,
        image_url: &str,
        unity_version: &str,
        cancelled: Option<&AtomicBool>,
        on_log: &(dyn Fn(&str) + Sync),
    ) -> Result<(), String> {
        let mut cookies = self.load_cookies()?;
        let body = json!({
            "name": name,
            "description": description,
            "assetUrl": bundle_url,
            "imageUrl": image_url,
            "tags": [],
            "releaseStatus": release_status,
            "platform": PLATFORM_PC,
            "unityVersion": unity_version,
            "assetVersion": 1,
        });
        let resp = self.send_api(
            "PUT",
            &format!("avatars/{avatar_id}"),
            &mut cookies,
            Some(&body),
            None,
            cancelled,
            Some(on_log),
        )?;
        ensure_success(&resp, &format!("PUT avatars/{avatar_id}"))?;
        Ok(())
    }

    pub fn inspect_file_security(
        &self,
        file_id: &str,
        cancelled: Option<&AtomicBool>,
        on_log: &(dyn Fn(&str) + Sync),
    ) -> Result<FileSecurityInfo, String> {
        let mut cookies = self.load_cookies()?;
        let resp = self.send_api(
            "GET",
            &format!("file/{file_id}"),
            &mut cookies,
            None,
            None,
            cancelled,
            Some(on_log),
        )?;
        ensure_success(&resp, &format!("GET file/{file_id}"))?;
        let val: Value = serde_json::from_str(&resp.text).unwrap_or(Value::Null);
        let ext = json_str(&val, "extension");
        let latest = latest_version_entry(&val);
        let version = latest
            .and_then(|l| l.get("version"))
            .and_then(|v| v.as_i64())
            .unwrap_or(-1) as i32;
        let file_status = latest
            .and_then(|l| l.get("file"))
            .map(|fd| json_str(fd, "status"))
            .unwrap_or_default();
        let signature_status = latest
            .and_then(|l| l.get("signature"))
            .map(|sd| json_str(sd, "status"))
            .unwrap_or_default();

        let mut info = FileSecurityInfo {
            file_id: file_id.to_string(),
            version,
            file_status,
            signature_status,
            security_status_code: -1,
            security_analysis: "not_checked".to_string(),
            security_message: String::new(),
        };

        if ext.eq_ignore_ascii_case(".vrca") && version > 0 {
            let sec_ep = format!("analysis/{file_id}/{version}/security");
            match self.send_api("GET", &sec_ep, &mut cookies, None, None, cancelled, Some(on_log)) {
                Ok(sec_resp) => {
                    info.security_status_code = sec_resp.status as i32;
                    info.security_message = compact_text(&sec_resp.text, 180);
                    if (200..300).contains(&sec_resp.status) {
                        info.security_analysis = "available".to_string();
                    } else if sec_resp.status == 403 {
                        info.security_analysis = "forbidden".to_string();
                    } else {
                        info.security_analysis = "pending_or_failed".to_string();
                    }
                }
                Err(e) => {
                    info.security_analysis = "error".to_string();
                    info.security_message = compact_text(&e, 180);
                }
            }
        }
        Ok(info)
    }

    pub fn wait_for_avatar_security_analysis(
        &self,
        file_id: &str,
        cancelled: Option<&AtomicBool>,
        on_log: &(dyn Fn(&str) + Sync),
        on_progress: Option<&(dyn Fn(u8) + Sync)>,
    ) -> Result<FileSecurityInfo, String> {
        let mut last = FileSecurityInfo {
            file_id: file_id.to_string(),
            ..Default::default()
        };
        const MAX_ATTEMPTS: usize = 100;
        for attempt in 1..=MAX_ATTEMPTS {
            check_cancelled(cancelled)?;
            last = self.inspect_file_security(file_id, cancelled, on_log)?;
            on_log(&format!(
                "[SECURITY] check {attempt}/{MAX_ATTEMPTS}: status={} analysis={}",
                last.security_status_code, last.security_analysis
            ));
            if let Some(cb) = on_progress {
                cb(((attempt * 95) / MAX_ATTEMPTS).min(95) as u8);
            }
            if last.security_status_code == 200 || last.security_status_code == 403 {
                if let Some(cb) = on_progress {
                    cb(100);
                }
                return Ok(last);
            }
            if last.security_status_code >= 400
                && last.security_status_code < 500
                && last.security_status_code != 404
                && last.security_status_code != 429
            {
                return Ok(last);
            }
            sleep_cancelable(3000, cancelled)?;
        }
        Ok(last)
    }

    /// Rollback intentionally ignores the job cancellation flag (cancelled = None)
    /// so stopping an in-flight upload reliably deletes reserved avatar / orphan files.
    pub fn rollback_avatar_and_files(
        &self,
        avatar_id: &str,
        image_file_id: &str,
        bundle_file_id: &str,
        on_log: &(dyn Fn(&str) + Sync),
    ) {
        let Ok(mut cookies) = self.load_cookies() else {
            return;
        };
        if !avatar_id.is_empty() {
            on_log(&format!("[ROLLBACK] 删除未提交完成的 avatar 记录: {avatar_id}"));
            match self.send_api(
                "DELETE",
                &format!("avatars/{avatar_id}"),
                &mut cookies,
                None,
                None,
                None,
                Some(on_log),
            ) {
                Ok(r) if (200..300).contains(&r.status) || r.status == 404 => {
                    on_log("[ROLLBACK] avatar 记录已清理。");
                }
                Ok(r) => on_log(&format!("[ROLLBACK] avatar 清理失败: HTTP {}", r.status)),
                Err(e) => on_log(&format!("[ROLLBACK] avatar 清理异常: {e}")),
            }
        }
        for fid in [image_file_id, bundle_file_id] {
            if !fid.is_empty() {
                on_log(&format!("[ROLLBACK] 删除本次新建的文件记录: {fid}"));
                match self.send_api(
                    "DELETE",
                    &format!("file/{fid}"),
                    &mut cookies,
                    None,
                    None,
                    None,
                    Some(on_log),
                ) {
                    Ok(r) if (200..300).contains(&r.status) || r.status == 404 => {
                        on_log(&format!("[ROLLBACK] 文件记录 {fid} 已清理。"));
                    }
                    Ok(r) => on_log(&format!("[ROLLBACK] 文件记录 {fid} 清理失败: HTTP {}", r.status)),
                    Err(e) => on_log(&format!("[ROLLBACK] 文件记录 {fid} 清理异常: {e}")),
                }
            }
        }
    }

    // =========================================================================
    //  World API (with accurate layered status semantics)
    // =========================================================================

    pub fn get_world(
        &self,
        world_id: &str,
        cancelled: Option<&AtomicBool>,
        on_log: &(dyn Fn(&str) + Sync),
    ) -> Result<ExistingWorldMeta, String> {
        let mut cookies = self.load_cookies()?;
        let resp = self.send_api(
            "GET",
            &format!("worlds/{world_id}"),
            &mut cookies,
            None,
            None,
            cancelled,
            Some(on_log),
        )?;
        ensure_success(&resp, &format!("GET worlds/{world_id}"))?;
        let v: Value = serde_json::from_str(&resp.text).unwrap_or(Value::Null);
        Ok(ExistingWorldMeta {
            world_id: world_id.to_string(),
            author_id: json_str(&v, "authorId"),
            name: json_str(&v, "name"),
            description: json_str(&v, "description"),
            release_status: json_str(&v, "releaseStatus"),
            capacity: v.get("capacity").and_then(|x| x.as_i64()).unwrap_or(32),
            recommended_capacity: v
                .get("recommendedCapacity")
                .and_then(|x| x.as_i64())
                .unwrap_or(16),
            tags: v
                .get("tags")
                .and_then(|x| x.as_array())
                .cloned()
                .unwrap_or_default(),
        })
    }

    pub fn submit_world_record(
        &self,
        payload: &WorldRecordPayload,
        cancelled: Option<&AtomicBool>,
        on_log: &(dyn Fn(&str) + Sync),
    ) -> Result<(), String> {
        let mut cookies = self.load_cookies()?;
        let mut map = serde_json::Map::new();
        if !payload.update_existing {
            map.insert("id".to_string(), Value::String(payload.world_id.clone()));
        }
        map.insert("name".to_string(), Value::String(payload.name.clone()));
        map.insert(
            "description".to_string(),
            Value::String(payload.description.clone()),
        );
        map.insert(
            "assetUrl".to_string(),
            Value::String(payload.asset_url.clone()),
        );
        map.insert(
            "imageUrl".to_string(),
            Value::String(payload.image_url.clone()),
        );
        map.insert("tags".to_string(), Value::Array(payload.tags.clone()));
        map.insert(
            "releaseStatus".to_string(),
            Value::String(payload.release_status.clone()),
        );
        map.insert(
            "platform".to_string(),
            Value::String(payload.platform.clone()),
        );
        map.insert(
            "unityVersion".to_string(),
            Value::String(payload.unity_version.clone()),
        );
        map.insert("assetVersion".to_string(), json!(4));
        map.insert("capacity".to_string(), json!(payload.capacity));
        map.insert(
            "recommendedCapacity".to_string(),
            json!(payload.recommended_capacity),
        );
        if let Some(sig) = &payload.world_signature {
            if !sig.trim().is_empty() {
                map.insert(
                    "worldSignature".to_string(),
                    Value::String(sig.trim().to_string()),
                );
            }
        }
        let body = Value::Object(map);
        let (method, ep) = if payload.update_existing {
            ("PUT", format!("worlds/{}", payload.world_id))
        } else {
            ("POST", "worlds".to_string())
        };
        let resp = self.send_api(
            method,
            &ep,
            &mut cookies,
            Some(&body),
            None,
            cancelled,
            Some(on_log),
        )?;
        ensure_success(&resp, &format!("{method} {ep}"))?;
        Ok(())
    }

    pub fn wait_for_world_file_processing(
        &self,
        file_id: &str,
        cancelled: Option<&AtomicBool>,
        on_log: &(dyn Fn(&str) + Sync),
        on_progress: Option<&(dyn Fn(u8) + Sync)>,
    ) -> Result<String, String> {
        let mut cookies = self.load_cookies()?;
        let mut last_status = "unknown".to_string();
        for attempt in 1..=12 {
            check_cancelled(cancelled)?;
            let resp = self.send_api(
                "GET",
                &format!("file/{file_id}"),
                &mut cookies,
                None,
                None,
                cancelled,
                Some(on_log),
            )?;
            if resp.status < 200 || resp.status >= 300 {
                break;
            }
            let val: Value = serde_json::from_str(&resp.text).unwrap_or(Value::Null);
            if let Some(latest) = latest_version_entry(&val) {
                last_status = latest
                    .get("file")
                    .map(|fd| json_str(fd, "status"))
                    .unwrap_or_else(|| "unknown".to_string());
                on_log(&format!(
                    "[WORLD_FILE] check {attempt}/12: fileStatus={last_status}"
                ));
                if let Some(cb) = on_progress {
                    cb(((attempt * 100) / 12).min(100) as u8);
                }
                if last_status.eq_ignore_ascii_case("complete") {
                    return Ok(last_status);
                }
                if is_terminal_file_status(&last_status) {
                    return Err(format!("世界文件服务端处理失败: {last_status}"));
                }
            }
            sleep_cancelable(3000, cancelled)?;
        }
        Ok(last_status)
    }

    // =========================================================================
    //  List & Download Own Avatars (.vrca)
    // =========================================================================

    pub fn list_vrca_files(&self) -> Result<Vec<VrcaFileEntry>, String> {
        let mut cookies = self.load_cookies()?;
        let avatar_meta = self.list_own_avatar_metadata(&mut cookies)?;
        let mut entries = Vec::new();
        let page_size = 100usize;
        let mut offset = 0usize;
        loop {
            let ep = format!("files?n={page_size}&offset={offset}");
            let resp = self.send_api("GET", &ep, &mut cookies, None, None, None, None)?;
            if resp.status == 401 || resp.status == 403 {
                return Err("未登录或登录已过期，请重新登录。".to_string());
            }
            ensure_success(&resp, &ep)?;
            let arr = serde_json::from_str::<Value>(&resp.text)
                .ok()
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();
            if arr.is_empty() {
                break;
            }
            for item in &arr {
                let ext = json_str(item, "extension");
                if !ext.eq_ignore_ascii_case(".vrca") {
                    continue;
                }
                let Some(latest) = latest_version_entry(item) else {
                    continue;
                };
                let fd = latest.get("file").unwrap_or(&Value::Null);
                let url = json_str(fd, "url");
                if url.is_empty() {
                    continue;
                }
                let id = json_str(item, "id");
                let mut name = json_str(item, "name");
                if name.is_empty() {
                    name = if id.is_empty() {
                        "VRCA".to_string()
                    } else {
                        id.clone()
                    };
                }
                let meta = avatar_meta.get(&id);
                entries.push(VrcaFileEntry {
                    id,
                    name,
                    extension: ext,
                    version: latest
                        .get("version")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(-1) as i32,
                    created_at: first_non_empty(
                        &json_str(latest, "created_at"),
                        &json_str(latest, "createdAt"),
                    ),
                    updated_at: first_non_empty(
                        &json_str(item, "updated_at"),
                        &json_str(item, "updatedAt"),
                    ),
                    url,
                    size_bytes: fd.get("sizeInBytes").and_then(|v| v.as_i64()).unwrap_or(-1),
                    avatar_id: meta.map(|m| m.0.clone()).unwrap_or_default(),
                    avatar_name: meta.map(|m| m.1.clone()).unwrap_or_default(),
                    description: meta.map(|m| m.2.clone()).unwrap_or_default(),
                    release_status: meta.map(|m| m.3.clone()).unwrap_or_default(),
                    image_url: meta.map(|m| m.4.clone()).unwrap_or_default(),
                    thumbnail_image_url: meta.map(|m| m.5.clone()).unwrap_or_default(),
                });
            }
            if arr.len() < page_size {
                break;
            }
            offset += page_size;
            thread::sleep(Duration::from_millis(50));
        }
        entries.sort_by(|a, b| {
            let left = first_non_empty(&b.created_at, &b.updated_at);
            let right = first_non_empty(&a.created_at, &a.updated_at);
            left.cmp(&right)
        });
        Ok(entries)
    }

    fn list_own_avatar_metadata(
        &self,
        cookies: &mut HashMap<String, String>,
    ) -> Result<HashMap<String, (String, String, String, String, String, String)>, String> {
        let mut map: HashMap<String, (String, String, String, String, String, String)> =
            HashMap::new();
        let page_size = 100usize;
        let mut offset = 0usize;
        loop {
            let ep = format!(
                "avatars?user=me&releaseStatus=all&sort=updated&order=descending&n={page_size}&offset={offset}"
            );
            let resp = self.send_api("GET", &ep, cookies, None, None, None, None)?;
            if resp.status == 401 || resp.status == 403 {
                return Err("未登录或登录已过期，请重新登录。".to_string());
            }
            if resp.status < 200 || resp.status >= 300 {
                break;
            }
            let arr = serde_json::from_str::<Value>(&resp.text)
                .ok()
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();
            if arr.is_empty() {
                break;
            }
            for av in &arr {
                let av_id = json_str(av, "id");
                let av_name = json_str(av, "name");
                let desc = json_str(av, "description");
                let rel = json_str(av, "releaseStatus");
                let img = json_str(av, "imageUrl");
                let thumb = first_non_empty(&json_str(av, "thumbnailImageUrl"), &img);
                let tuple = (av_id, av_name, desc, rel, img, thumb);
                if let Some(pkgs) = av.get("unityPackages").and_then(|v| v.as_array()) {
                    for pkg in pkgs {
                        let fid = extract_file_id(&json_str(pkg, "assetUrl"));
                        if !fid.is_empty() && !map.contains_key(&fid) {
                            map.insert(fid, tuple.clone());
                        }
                    }
                }
                for field in ["unityPackageUrl", "assetUrl"] {
                    let fid = extract_file_id(&json_str(av, field));
                    if !fid.is_empty() && !map.contains_key(&fid) {
                        map.insert(fid, tuple.clone());
                    }
                }
            }
            if arr.len() < page_size {
                break;
            }
            offset += page_size;
            thread::sleep(Duration::from_millis(50));
        }
        Ok(map)
    }

    pub fn download_image_bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        let cookies = self.load_cookies()?;
        let headers = if is_vrchat_host(url) {
            self.build_api_headers(Some(&cookies), None)
        } else {
            let mut h = HeaderMap::new();
            h.insert(USER_AGENT, HeaderValue::from_static(UPLOAD_USER_AGENT));
            h
        };
        let mut resp = self
            .api_client
            .get(url)
            .headers(headers)
            .send()
            .map_err(|e| format!("下载封面失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("下载封面失败: HTTP {}", resp.status().as_u16()));
        }
        let mut buf = Vec::new();
        let mut chunk = [0u8; 64 * 1024];
        loop {
            let n = resp
                .read(&mut chunk)
                .map_err(|e| format!("读取封面流失败: {e}"))?;
            if n == 0 {
                break;
            }
            if buf.len() + n > 32 * 1024 * 1024 {
                return Err("封面超过 32 MiB 限制。".to_string());
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        Ok(buf)
    }

    pub fn download_url_to_file(
        &self,
        url: &str,
        target_path: &Path,
        cancelled: Option<&AtomicBool>,
        on_progress: Option<&(dyn Fn(u64, u64) + Sync)>,
    ) -> Result<u64, String> {
        check_cancelled(cancelled)?;
        let cookies = self.load_cookies()?;
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建下载目录失败: {e}"))?;
        }
        let headers = if is_vrchat_host(url) {
            self.build_api_headers(Some(&cookies), None)
        } else {
            let mut h = HeaderMap::new();
            h.insert(USER_AGENT, HeaderValue::from_static(UPLOAD_USER_AGENT));
            h
        };
        let mut resp = self
            .transfer_client
            .get(url)
            .headers(headers)
            .send()
            .map_err(|e| format!("下载请求失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("下载失败: HTTP {}", resp.status().as_u16()));
        }
        let total = resp.content_length().unwrap_or(0);
        let partial = target_path.with_extension(format!("part-{}", uuid::Uuid::new_v4().simple()));
        let res = (|| -> Result<u64, String> {
            let mut out =
                File::create(&partial).map_err(|e| format!("创建临时下载文件失败: {e}"))?;
            let mut buf = vec![0u8; 512 * 1024];
            let mut written = 0u64;
            loop {
                check_cancelled(cancelled)?;
                let n = resp
                    .read(&mut buf)
                    .map_err(|e| format!("读取下载流失败: {e}"))?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])
                    .map_err(|e| format!("写入下载文件失败: {e}"))?;
                written += n as u64;
                if let Some(cb) = on_progress {
                    cb(written, total);
                }
            }
            out.flush().map_err(|e| format!("刷新下载文件失败: {e}"))?;
            Ok(written)
        })();
        match res {
            Ok(written) => {
                if target_path.exists() {
                    let _ = fs::remove_file(target_path);
                }
                fs::rename(&partial, target_path)
                    .map_err(|e| format!("重命名下载文件失败: {e}"))?;
                Ok(written)
            }
            Err(e) => {
                let _ = fs::remove_file(&partial);
                Err(e)
            }
        }
    }
}

// =========================================================================
//  Helpers
// =========================================================================

pub fn extract_file_id(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    let Some(idx) = lower.find("file_") else {
        return String::new();
    };
    let bytes = url.as_bytes();
    let mut end = idx;
    while end < bytes.len() {
        let b = bytes[end];
        if !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
            break;
        }
        end += 1;
    }
    url[idx..end].to_string()
}

fn is_vrchat_host(url: &str) -> bool {
    if let Ok(parsed) = reqwest::Url::parse(url) {
        if let Some(host) = parsed.host_str() {
            return host.eq_ignore_ascii_case("vrchat.cloud")
                || host.to_ascii_lowercase().ends_with(".vrchat.cloud");
        }
    }
    false
}

fn mime_type_for_ext(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        ".vrcw" => "application/x-world",
        ".vrca" => "application/x-avatar",
        ".vrcp" => "application/x-prop",
        ".jpg" | ".jpeg" => "image/jpg",
        ".png" => "image/png",
        ".webp" => "image/webp",
        ".sig" => "application/x-rsync-signature",
        ".delta" => "application/x-rsync-delta",
        _ => "application/octet-stream",
    }
}

fn choose_multipart_part_size(file_size: u64) -> usize {
    if let Ok(raw) = std::env::var("HOTUPLOAD_MULTIPART_MB") {
        if let Ok(mb) = raw.trim().parse::<usize>() {
            return mb.clamp(5, 100) * 1024 * 1024;
        }
    }
    if file_size <= 128 * 1024 * 1024 {
        16 * 1024 * 1024
    } else if file_size <= 384 * 1024 * 1024 {
        24 * 1024 * 1024
    } else if file_size <= 768 * 1024 * 1024 {
        32 * 1024 * 1024
    } else {
        48 * 1024 * 1024
    }
}

fn choose_parallel_parts() -> usize {
    if let Ok(raw) = std::env::var("HOTUPLOAD_PARALLEL_PARTS") {
        if let Ok(n) = raw.trim().parse::<usize>() {
            return n.clamp(1, 12);
        }
    }
    4
}

fn latest_version_entry(file_json: &Value) -> Option<&Value> {
    let arr = file_json.get("versions")?.as_array()?;
    arr.iter()
        .max_by_key(|v| v.get("version").and_then(|n| n.as_i64()).unwrap_or(0))
}

fn json_str(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

fn first_non_empty(a: &str, b: &str) -> String {
    if !a.trim().is_empty() {
        a.to_string()
    } else {
        b.to_string()
    }
}

fn detect_2fa_type(parsed: &Value, raw_text: &str) -> String {
    if let Some(arr) = parsed
        .get("requiresTwoFactorAuth")
        .and_then(|v| v.as_array())
    {
        if !arr.is_empty() {
            for item in arr {
                let s = item.as_str().unwrap_or("").to_ascii_lowercase();
                if s.contains("email") {
                    return "email".to_string();
                }
                if s.contains("totp") || s.contains("otp") {
                    return "totp".to_string();
                }
            }
            return "totp".to_string();
        }
    }
    let lower = raw_text.to_ascii_lowercase();
    if lower.contains("requirestwofactorauth") {
        if lower.contains("email") {
            return "email".to_string();
        }
        return "totp".to_string();
    }
    String::new()
}

fn is_transient_status(status: u16) -> bool {
    status == 408 || status == 425 || status == 429 || (500..=599).contains(&status)
}

fn is_terminal_file_status(status: &str) -> bool {
    status.eq_ignore_ascii_case("error")
        || status.eq_ignore_ascii_case("failed")
        || status.eq_ignore_ascii_case("deleted")
}

fn ensure_success(resp: &HttpResp, label: &str) -> Result<(), String> {
    if (200..300).contains(&resp.status) {
        return Ok(());
    }
    Err(format!(
        "{label} 失败 (HTTP {}): {}",
        resp.status,
        compact_text(&protect_diagnostic_text(&resp.text), 260)
    ))
}

fn compact_text(s: &str, max_len: usize) -> String {
    let clean = s
        .replace(['\r', '\n', '\t'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if clean.chars().count() <= max_len {
        clean
    } else {
        format!("{}...", clean.chars().take(max_len).collect::<String>())
    }
}

fn check_cancelled(cancelled: Option<&AtomicBool>) -> Result<(), String> {
    if let Some(c) = cancelled {
        if c.load(Ordering::Relaxed) {
            return Err("上传任务已停止。".to_string());
        }
    }
    Ok(())
}

fn sleep_cancelable(ms: u64, cancelled: Option<&AtomicBool>) -> Result<(), String> {
    let mut rem = ms;
    while rem > 0 {
        check_cancelled(cancelled)?;
        let step = rem.min(200);
        thread::sleep(Duration::from_millis(step));
        rem -= step;
    }
    Ok(())
}

fn with_retry<T, F>(
    label: &str,
    cancelled: Option<&AtomicBool>,
    on_log: &(dyn Fn(&str) + Sync),
    mut f: F,
) -> Result<T, String>
where
    F: FnMut() -> Result<T, String>,
{
    let mut last_err = String::new();
    for attempt in 1..=MAX_RETRY_ATTEMPTS {
        check_cancelled(cancelled)?;
        match f() {
            Ok(v) => return Ok(v),
            Err(e) => {
                if e.contains("上传任务已停止") {
                    return Err(e);
                }
                last_err = e;
                if attempt >= MAX_RETRY_ATTEMPTS {
                    break;
                }
                on_log(&format!(
                    "[RETRY] {label} 失败，重试 {attempt}/{MAX_RETRY_ATTEMPTS}: {last_err}"
                ));
                let delay = (1500u64 * (attempt as u64) * (attempt as u64)).min(30_000);
                sleep_cancelable(delay, cancelled)?;
            }
        }
    }
    Err(format!("{label} 重试后仍失败: {last_err}"))
}
