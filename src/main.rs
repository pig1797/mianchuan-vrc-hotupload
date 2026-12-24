#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth_store;
mod cab_patch;
mod default_cover;
mod hotswap;
mod lzma_native;
mod pipeline;
mod preflight;
mod redact;
mod rsync_sig;
mod serialized_file;
mod typetree;
mod types;
mod ui_html;
mod unityfs;
mod vrc_api;
mod world_sign;

use crate::auth_store::{resolve_default_auth_dir, AuthStore};
use crate::pipeline::{scan_folder, PipelineManager};
use crate::types::{UploadAvatarRequest, UploadWorldRequest, VrcaFileEntry};
use crate::unityfs::BundleCompression;
use crate::vrc_api::VrcApiClient;
use base64::Engine as _;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

#[derive(Debug)]
enum UserEvent {
    EvalJs(String),
}

#[derive(Debug, Deserialize)]
struct IpcEnvelope {
    id: u64,
    cmd: String,
    #[serde(default)]
    payload: Value,
}

fn attach_parent_console_if_cli() {
    #[cfg(windows)]
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn AttachConsole(dw_process_id: u32) -> i32;
        }
        const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1].starts_with("--") {
        attach_parent_console_if_cli();
        let code = run_cli(&args[1..]);
        std::process::exit(code);
    }

    if let Err(e) = run_gui() {
        eprintln!("GUI 启动失败: {e}");
        std::process::exit(1);
    }
}

// =============================================================================
//  CLI / Headless Self-Test & Parity Commands
// =============================================================================

fn run_cli(args: &[String]) -> i32 {
    match args[0].as_str() {
        "--self-test" => {
            println!("[SELF-TEST] Mianchuan Uploader Rust v{}", env!("CARGO_PKG_VERSION"));
            let md4 = cab_patch::md4_hex_lower("test");
            if md4 != "db346d691d7acc4dc2625db19f9e3f52" {
                eprintln!("[FAIL] MD4 RFC1320 mismatch: {md4}");
                return 1;
            }
            let sig = rsync_sig::compute_signature_bytes(&[]);
            if sig != [0x72, 0x73, 0x01, 0x37, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x20] {
                eprintln!("[FAIL] librsync empty signature header mismatch");
                return 1;
            }
            let plain = b"dpapi-self-test-payload";
            match auth_store::dpapi_protect(plain).and_then(|c| auth_store::dpapi_unprotect(&c)) {
                Ok(out) if out == plain => {}
                Ok(_) => {
                    eprintln!("[FAIL] DPAPI roundtrip data mismatch");
                    return 1;
                }
                Err(e) => {
                    eprintln!("[FAIL] DPAPI roundtrip error: {e}");
                    return 1;
                }
            }
            let tmp_cover = std::env::temp_dir().join("mc_selftest_cover.png");
            if let Err(e) = default_cover::write_neutral_landscape_png(&tmp_cover)
                .and_then(|_| default_cover::validate_cover_image(&tmp_cover))
            {
                eprintln!("[FAIL] default cover generation/validation: {e}");
                return 1;
            }
            let _ = std::fs::remove_file(&tmp_cover);
            let redacted = redact::protect_diagnostic_url(
                "https://files.vrchat.cloud/a?X-Amz-Signature=secret123&auth=tok",
            );
            if redacted.contains("secret123") || redacted.contains("tok") {
                eprintln!("[FAIL] URL redaction leaked query: {redacted}");
                return 1;
            }
            println!("[OK] MD4, librsync, DPAPI, PNG cover, URL redaction all passed.");
            0
        }
        "--preflight" => {
            let Some(path) = args.get(1) else {
                eprintln!("用法: --preflight <vrca_path> [--avatar-id <id>] [--output-mode] [--full]");
                return 2;
            };
            let mut expected_id: Option<String> = None;
            let mut input_mode = true;
            let mut quick = true;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--avatar-id" => {
                        if let Some(v) = args.get(i + 1) {
                            expected_id = Some(v.clone());
                            i += 1;
                        }
                    }
                    "--output-mode" => input_mode = false,
                    "--full" => quick = false,
                    _ => {}
                }
                i += 1;
            }
            let rep = preflight::preflight_avatar(
                Path::new(path),
                expected_id.as_deref(),
                quick,
                input_mode,
            );
            println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
            if rep.is_blocking(!input_mode) { 1 } else { 0 }
        }
        "--hotswap-avatar" => {
            if args.len() < 4 {
                eprintln!("用法: --hotswap-avatar <in.vrca> <out.vrca> <avtr_uuid>");
                return 2;
            }
            let log = |m: &str| println!("{m}");
            match hotswap::hotswap_avatar(
                Path::new(&args[1]),
                Path::new(&args[2]),
                &args[3],
                None,
                &log,
                None,
            ) {
                Ok(out) => {
                    println!("{}", serde_json::to_string_pretty(&out.diff).unwrap_or_default());
                    0
                }
                Err(e) => {
                    eprintln!("[ERR] {e}");
                    1
                }
            }
        }
        "--hotswap-world" => {
            if args.len() < 4 {
                eprintln!("用法: --hotswap-world <in.vrcw> <out.vrcw> <wrld_uuid> [--platform 19|13] [--comp lz4|lz4hc|lzma|none]");
                return 2;
            }
            let mut platform: Option<i32> = None;
            let mut comp: Option<BundleCompression> = Some(BundleCompression::Lz4);
            let mut i = 4;
            while i < args.len() {
                match args[i].as_str() {
                    "--platform" => {
                        if let Some(v) = args.get(i + 1) {
                            platform = v.parse::<i32>().ok();
                            i += 1;
                        }
                    }
                    "--comp" => {
                        if let Some(v) = args.get(i + 1) {
                            comp = match v.to_ascii_lowercase().as_str() {
                                "none" => Some(BundleCompression::None),
                                "lzma" => Some(BundleCompression::Lzma),
                                "lz4hc" => Some(BundleCompression::Lz4Hc),
                                _ => Some(BundleCompression::Lz4),
                            };
                            i += 1;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            let log = |m: &str| println!("{m}");
            match hotswap::hotswap_world(
                Path::new(&args[1]),
                Path::new(&args[2]),
                &args[3],
                platform,
                comp,
                None,
                &log,
                None,
            ) {
                Ok(out) => {
                    println!("{}", serde_json::to_string_pretty(&out.diff).unwrap_or_default());
                    0
                }
                Err(e) => {
                    eprintln!("[ERR] {e}");
                    1
                }
            }
        }
        "--probe-world" => {
            let Some(path) = args.get(1) else {
                eprintln!("用法: --probe-world <path.vrcw>");
                return 2;
            };
            match hotswap::probe_world(Path::new(path), None) {
                Ok(info) => {
                    println!("{}", serde_json::to_string_pretty(&info).unwrap_or_default());
                    0
                }
                Err(e) => {
                    eprintln!("[ERR] {e}");
                    1
                }
            }
        }
        "--rsync-sig" => {
            if args.len() < 3 {
                eprintln!("用法: --rsync-sig <input> <output.sig>");
                return 2;
            }
            match rsync_sig::generate_signature_file(Path::new(&args[1]), Path::new(&args[2]), None) {
                Ok(res) => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "source_size": res.source_size,
                            "signature_size": res.signature_size,
                        }))
                        .unwrap_or_default()
                    );
                    0
                }
                Err(e) => {
                    eprintln!("[ERR] {e}");
                    1
                }
            }
        }
        "--world-sign" => {
            let Some(path) = args.get(1) else {
                eprintln!("用法: --world-sign <path.vrcw>");
                return 2;
            };
            match world_sign::extract_world_signature(Path::new(path)) {
                Ok(Some(sig)) => {
                    println!("{sig}");
                    0
                }
                Ok(None) => {
                    println!("(no embedded VRCF signature)");
                    0
                }
                Err(e) => {
                    eprintln!("[ERR] {e}");
                    1
                }
            }
        }
        other => {
            eprintln!("未知参数: {other}");
            eprintln!("可用参数: --self-test | --preflight | --hotswap-avatar | --hotswap-world | --probe-world | --rsync-sig | --world-sign");
            2
        }
    }
}

// =============================================================================
//  Desktop GUI (tao + wry WebView2)
// =============================================================================

fn resolve_runtime_dir() -> PathBuf {
    let base = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("_runtime")
}

fn push_event(proxy: &EventLoopProxy<UserEvent>, event: &str, payload: Value) {
    let ev_json = serde_json::to_string(event).unwrap_or_else(|_| "\"\"".to_string());
    let pay_json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
    let js = format!("window.__onIpcEvent && window.__onIpcEvent({ev_json}, {pay_json});");
    let _ = proxy.send_event(UserEvent::EvalJs(js));
}

fn push_response(proxy: &EventLoopProxy<UserEvent>, id: u64, ok: bool, data: Value) {
    let data_json = serde_json::to_string(&data).unwrap_or_else(|_| "null".to_string());
    let js = format!(
        "window.__onIpcResponse && window.__onIpcResponse({id}, {}, {data_json});",
        if ok { "true" } else { "false" }
    );
    let _ = proxy.send_event(UserEvent::EvalJs(js));
}

fn run_gui() -> Result<(), String> {
    let runtime_dir = resolve_runtime_dir();
    let _ = std::fs::create_dir_all(&runtime_dir);
    let (auth_dir, _) = resolve_default_auth_dir(&runtime_dir);
    let auth_store = AuthStore::new(auth_dir);
    let api = Arc::new(VrcApiClient::new(auth_store)?);
    let pipeline = Arc::new(PipelineManager::new(runtime_dir.clone(), api.clone()));

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    {
        let p = proxy.clone();
        pipeline.set_event_sink(Arc::new(move |ev, val| {
            push_event(&p, ev, val);
        }));
    }

    let window = WindowBuilder::new()
        .with_title(format!("眠川 VRC 热上传 v{}", env!("CARGO_PKG_VERSION")))
        .with_inner_size(LogicalSize::new(1180.0, 780.0))
        .with_min_inner_size(LogicalSize::new(1020.0, 640.0))
        .build(&event_loop)
        .map_err(|e| format!("创建窗口失败: {e}"))?;

    let ipc_api = api.clone();
    let ipc_pipeline = pipeline.clone();
    let ipc_proxy = proxy.clone();
    let drop_proxy = proxy.clone();
    let webview = WebViewBuilder::new()
        .with_html(ui_html::INDEX_HTML)
        .with_background_color((15, 18, 24, 255))
        .with_drag_drop_handler(move |ev| {
            match ev {
                wry::DragDropEvent::Enter { .. } => {
                    push_event(&drop_proxy, "drag_hover", json!({ "hover": true }));
                }
                wry::DragDropEvent::Leave => {
                    push_event(&drop_proxy, "drag_hover", json!({ "hover": false }));
                }
                wry::DragDropEvent::Drop { paths, .. } => {
                    push_event(&drop_proxy, "drag_hover", json!({ "hover": false }));
                    if !paths.is_empty() {
                        let items: Vec<Value> = paths
                            .iter()
                            .map(|p| {
                                json!({
                                    "path": p.display().to_string(),
                                    "is_dir": p.is_dir(),
                                })
                            })
                            .collect();
                        push_event(&drop_proxy, "files_dropped", json!({ "items": items }));
                    }
                }
                _ => {}
            }
            true
        })
        .with_ipc_handler(move |msg| {
            let raw = msg.body().to_string();
            let api_c = ipc_api.clone();
            let pipe_c = ipc_pipeline.clone();
            let proxy_c = ipc_proxy.clone();
            thread::spawn(move || {
                let Ok(env) = serde_json::from_str::<IpcEnvelope>(&raw) else {
                    return;
                };
                match handle_ipc(&env.cmd, env.payload, &api_c, &pipe_c, &proxy_c) {
                    Ok(val) => push_response(&proxy_c, env.id, true, val),
                    Err(err) => push_response(&proxy_c, env.id, false, Value::String(err)),
                }
            });
        })
        .build(&window)
        .map_err(|e| format!("初始化 WebView2 失败（请确认系统已安装 Microsoft Edge WebView2 Runtime）: {e}"))?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::EvalJs(js)) => {
                let _ = webview.evaluate_script(&js);
            }
            _ => {}
        }
    });
}

fn handle_ipc(
    cmd: &str,
    payload: Value,
    api: &Arc<VrcApiClient>,
    pipeline: &Arc<PipelineManager>,
    proxy: &EventLoopProxy<UserEvent>,
) -> Result<Value, String> {
    match cmd {
        "auth_status" => {
            if let Some(cache) = api.cached_auth() {
                Ok(json!({
                    "logged_in": true,
                    "username": cache.username,
                    "display_name": cache.display_name,
                    "user_id": cache.user_id,
                }))
            } else {
                Ok(json!({ "logged_in": false }))
            }
        }
        "login_start" => {
            let username = payload.get("username").and_then(|v| v.as_str()).unwrap_or("");
            let password = payload.get("password").and_then(|v| v.as_str()).unwrap_or("");
            let res = api.login_start(username, password)?;
            Ok(json!(res))
        }
        "login_verify_2fa" => {
            let username = payload.get("username").and_then(|v| v.as_str()).unwrap_or("");
            let code = payload.get("code").and_then(|v| v.as_str()).unwrap_or("");
            let kind = payload
                .get("two_factor_type")
                .and_then(|v| v.as_str())
                .unwrap_or("totp");
            let res = api.login_verify_2fa(username, code, kind)?;
            Ok(json!(res))
        }
        "who_am_i" => match api.who_am_i()? {
            Some((display, id)) => Ok(json!({
                "logged_in": true,
                "display_name": display,
                "user_id": id,
            })),
            None => Ok(json!({ "logged_in": false })),
        },
        "logout" => {
            api.logout();
            Ok(json!({ "ok": true }))
        }
        "pick_file" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("选择文件");
            let filters: Vec<String> = payload
                .get("filters")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let mut dlg = rfd::FileDialog::new().set_title(title);
            if !filters.is_empty() {
                let refs: Vec<&str> = filters.iter().map(|s| s.as_str()).collect();
                dlg = dlg.add_filter("支持的文件", &refs);
            }
            let picked = dlg.pick_file();
            Ok(json!({
                "path": picked.map(|p| p.display().to_string()).unwrap_or_default()
            }))
        }
        "pick_folder" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("选择目录");
            let picked = rfd::FileDialog::new().set_title(title).pick_folder();
            Ok(json!({
                "path": picked.map(|p| p.display().to_string()).unwrap_or_default()
            }))
        }
        "open_dir" => {
            let kind = payload.get("kind").and_then(|v| v.as_str()).unwrap_or("logs");
            let dir = match kind {
                "receipts" => pipeline.receipts_dir(),
                "checkpoints" => pipeline.checkpoints_dir(),
                _ => pipeline.logs_dir(),
            };
            let _ = std::fs::create_dir_all(&dir);
            let _ = Command::new("explorer").arg(&dir).spawn();
            Ok(json!({ "path": dir.display().to_string() }))
        }
        "preflight_avatar" => {
            let path = payload.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let rep = preflight::preflight_avatar(Path::new(path), None, true, true);
            Ok(json!(rep))
        }
        "probe_world" => {
            let path = payload.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let info = hotswap::probe_world(Path::new(path), None)?;
            Ok(json!(info))
        }
        "start_avatar_upload" => {
            let req: UploadAvatarRequest =
                serde_json::from_value(payload).map_err(|e| format!("参数解析失败: {e}"))?;
            let snap = pipeline.start_avatar_upload(req, None)?;
            Ok(json!(snap))
        }
        "start_world_upload" => {
            let req: UploadWorldRequest =
                serde_json::from_value(payload).map_err(|e| format!("参数解析失败: {e}"))?;
            let snap = pipeline.start_world_upload(req, None)?;
            Ok(json!(snap))
        }
        "scan_folder" => {
            let path = payload.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let list = scan_folder(Path::new(path))?;
            Ok(json!(list))
        }
        "list_jobs" => Ok(json!(pipeline.list_jobs())),
        "clear_finished_jobs" => {
            let removed = pipeline.clear_finished_jobs();
            Ok(json!({ "removed": removed }))
        }
        "open_log_file" => {
            let job_id = payload.get("job_id").and_then(|v| v.as_str()).unwrap_or("");
            let log_path = pipeline
                .list_jobs()
                .into_iter()
                .find(|j| j.job_id == job_id)
                .map(|j| j.log_path)
                .unwrap_or_default();
            if log_path.is_empty() || !Path::new(&log_path).exists() {
                return Err("日志文件尚未生成或不存在。".to_string());
            }
            let _ = Command::new("notepad.exe").arg(&log_path).spawn();
            Ok(json!({ "path": log_path }))
        }
        "get_job_logs" => {
            let job_id = payload.get("job_id").and_then(|v| v.as_str()).unwrap_or("");
            Ok(json!(pipeline.get_job_logs(job_id)))
        }
        "cancel_job" => {
            let job_id = payload.get("job_id").and_then(|v| v.as_str()).unwrap_or("");
            pipeline.cancel_job(job_id)?;
            Ok(json!({ "ok": true }))
        }
        "list_checkpoints" => Ok(json!(pipeline.list_checkpoints())),
        "delete_checkpoint" => {
            let task_id = payload.get("task_id").and_then(|v| v.as_str()).unwrap_or("");
            pipeline.delete_checkpoint(task_id)?;
            Ok(json!({ "ok": true }))
        }
        "resume_checkpoint" => {
            let task_id = payload.get("task_id").and_then(|v| v.as_str()).unwrap_or("");
            let cp = pipeline
                .list_checkpoints()
                .into_iter()
                .find(|c| c.task_id == task_id)
                .ok_or_else(|| format!("未找到断点: {task_id}"))?;
            if cp.kind == "avatar" {
                let req = UploadAvatarRequest {
                    vrca_path: cp.source_path.clone(),
                    name: cp.name.clone(),
                    description: String::new(),
                    image_path: cp.image_path.clone(),
                    release_status: "private".to_string(),
                };
                let snap = pipeline.start_avatar_upload(req, Some(cp.task_id))?;
                Ok(json!(snap))
            } else {
                let (pc_path, quest_path, pc_sig, quest_sig) = if cp.platform == "android" {
                    (
                        String::new(),
                        cp.source_path.clone(),
                        String::new(),
                        cp.signature_path.clone(),
                    )
                } else {
                    (
                        cp.source_path.clone(),
                        String::new(),
                        cp.signature_path.clone(),
                        String::new(),
                    )
                };
                let req = UploadWorldRequest {
                    pc_vrcw_path: pc_path,
                    quest_vrcw_path: quest_path,
                    name: cp.name.clone(),
                    description: String::new(),
                    image_path: cp.image_path.clone(),
                    release_status: "private".to_string(),
                    world_id: cp.target_id.clone(),
                    pc_signature_path: pc_sig,
                    quest_signature_path: quest_sig,
                };
                let snap = pipeline.start_world_upload(req, Some(cp))?;
                Ok(json!(snap))
            }
        }
        "list_receipts" => {
            let q = payload.get("query").and_then(|v| v.as_str()).unwrap_or("");
            Ok(json!(pipeline.list_receipts(q)))
        }
        "list_vrca_files" => {
            let list = api.list_vrca_files()?;
            Ok(json!(list))
        }
        "preview_local_image" => {
            let raw_path = payload
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let (target, is_default) = if raw_path.is_empty() {
                (default_cover::ensure_default_cover(pipeline.runtime_dir())?, true)
            } else {
                let p = PathBuf::from(raw_path);
                if p.exists() {
                    (p, false)
                } else {
                    (default_cover::ensure_default_cover(pipeline.runtime_dir())?, true)
                }
            };
            let meta = std::fs::metadata(&target).map_err(|e| format!("读取封面失败: {e}"))?;
            if meta.len() > 16 * 1024 * 1024 {
                return Err("封面图片超过 16 MiB，无法预览。".to_string());
            }
            let bytes = std::fs::read(&target).map_err(|e| format!("读取封面失败: {e}"))?;
            let (data_url, _) = bytes_to_image_data_url(&bytes);
            Ok(json!({
                "data_url": data_url,
                "is_default": is_default,
                "path": target.display().to_string(),
            }))
        }
        "preview_remote_image" => {
            let primary = payload
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let fallback_url = payload
                .get("fallback_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let (data_url, is_default) = fetch_or_load_remote_cover(
                api,
                pipeline.runtime_dir(),
                primary,
                fallback_url,
            )?;
            Ok(json!({
                "data_url": data_url,
                "is_default": is_default,
            }))
        }
        "prefetch_remote_images" => {
            let items: Vec<(String, String, String)> = payload
                .get("items")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| {
                            let id = x.get("id").and_then(|v| v.as_str())?.to_string();
                            let url = x.get("url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let fb = x.get("fallback_url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            Some((id, url, fb))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let total = items.len();
            let gen = PREFETCH_GEN.fetch_add(1, Ordering::SeqCst) + 1;
            if total > 0 {
                let items_arc = Arc::new(items);
                let next_idx = Arc::new(AtomicUsize::new(0));
                let workers = total.min(6);
                let runtime_dir = pipeline.runtime_dir().to_path_buf();
                for _ in 0..workers {
                    let items_c = items_arc.clone();
                    let idx_c = next_idx.clone();
                    let api_c = api.clone();
                    let proxy_c = proxy.clone();
                    let rt_c = runtime_dir.clone();
                    thread::spawn(move || loop {
                        if PREFETCH_GEN.load(Ordering::Relaxed) != gen {
                            break;
                        }
                        let i = idx_c.fetch_add(1, Ordering::Relaxed);
                        if i >= items_c.len() {
                            break;
                        }
                        let (id, url, fb) = &items_c[i];
                        if let Ok((data_url, is_default)) =
                            fetch_or_load_remote_cover(&api_c, &rt_c, url, fb)
                        {
                            if PREFETCH_GEN.load(Ordering::Relaxed) != gen {
                                break;
                            }
                            push_event(
                                &proxy_c,
                                "remote_image_ready",
                                json!({
                                    "id": id,
                                    "url": if !url.is_empty() { url } else { fb },
                                    "data_url": data_url,
                                    "is_default": is_default,
                                    "done": i + 1,
                                    "total": items_c.len(),
                                }),
                            );
                        }
                    });
                }
            }
            Ok(json!({ "started": total }))
        }
        "download_vrca_batch" => {
            let target_dir = payload
                .get("target_dir")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let download_cover = payload
                .get("download_cover")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let download_description = payload
                .get("download_description")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let items: Vec<VrcaFileEntry> = payload
                .get("items")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            if target_dir.is_empty() || items.is_empty() {
                return Err("请选择保存目录和待下载模型。".to_string());
            }
            let total = items.len();
            let mut downloaded = 0usize;
            let mut covers_saved = 0usize;
            let mut descriptions_saved = 0usize;
            for (idx, item) in items.iter().enumerate() {
                let raw_name = if !item.avatar_name.is_empty() {
                    item.avatar_name.clone()
                } else {
                    item.name.clone()
                };
                let safe_name: String = raw_name
                    .trim()
                    .chars()
                    .map(|c| match c {
                        '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                        _ => c,
                    })
                    .collect();
                let safe_name = if safe_name.is_empty() {
                    item.id.clone()
                } else {
                    safe_name
                };
                let short_id = if !item.avatar_id.is_empty() {
                    item.avatar_id.chars().take(13).collect::<String>()
                } else {
                    item.id.chars().take(13).collect::<String>()
                };
                let item_dir = Path::new(target_dir).join(format!("{safe_name}_{short_id}"));
                let _ = std::fs::create_dir_all(&item_dir);
                let out_path = item_dir.join(format!("{safe_name}.vrca"));
                push_event(
                    proxy,
                    "download_progress",
                    json!({ "message": format!("正在下载模型 ({}/{total}): {}", idx + 1, safe_name) }),
                );
                api.download_url_to_file(&item.url, &out_path, None, None)?;
                downloaded += 1;

                if download_cover {
                    let cover_url = if !item.image_url.trim().is_empty() {
                        item.image_url.trim()
                    } else {
                        item.thumbnail_image_url.trim()
                    };
                    if !cover_url.is_empty() {
                        push_event(
                            proxy,
                            "download_progress",
                            json!({ "message": format!("正在下载封面 ({}/{total}): {}", idx + 1, safe_name) }),
                        );
                        if let Ok(img_bytes) = api.download_image_bytes(cover_url) {
                            if !img_bytes.is_empty() {
                                let (_, ext) = detect_image_mime_ext(&img_bytes);
                                let cover_path = item_dir.join(format!("cover.{ext}"));
                                if std::fs::write(&cover_path, &img_bytes).is_ok() {
                                    covers_saved += 1;
                                }
                            }
                        }
                    }
                }

                if download_description && !item.description.trim().is_empty() {
                    let desc_path = item_dir.join("简介.txt");
                    if std::fs::write(&desc_path, item.description.trim()).is_ok() {
                        descriptions_saved += 1;
                    }
                }
            }
            push_event(
                proxy,
                "download_progress",
                json!({
                    "message": format!(
                        "下载完成：模型 {downloaded}/{total}，封面 {covers_saved} 张，简介 {descriptions_saved} 份 → {target_dir}"
                    )
                }),
            );
            Ok(json!({
                "downloaded": downloaded,
                "total": total,
                "covers_saved": covers_saved,
                "descriptions_saved": descriptions_saved,
            }))
        }
        other => Err(format!("未知 IPC 命令: {other}")),
    }
}

static PREFETCH_GEN: AtomicU64 = AtomicU64::new(0);

fn cover_cache_path(runtime_dir: &Path, url: &str) -> PathBuf {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(url.as_bytes());
    let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    runtime_dir.join("thumb_cache").join(format!("{}.img", &hex[..24]))
}

fn fetch_or_load_remote_cover(
    api: &VrcApiClient,
    runtime_dir: &Path,
    primary: &str,
    fallback_url: &str,
) -> Result<(String, bool), String> {
    let cache_dir = runtime_dir.join("thumb_cache");
    let _ = std::fs::create_dir_all(&cache_dir);
    for candidate in [primary, fallback_url] {
        if candidate.is_empty() {
            continue;
        }
        let cp = cover_cache_path(runtime_dir, candidate);
        if let Ok(bytes) = std::fs::read(&cp) {
            if !bytes.is_empty() {
                let (data_url, _) = bytes_to_image_data_url(&bytes);
                return Ok((data_url, false));
            }
        }
        if let Ok(bytes) = api.download_image_bytes(candidate) {
            if !bytes.is_empty() {
                let _ = std::fs::write(&cp, &bytes);
                let (data_url, _) = bytes_to_image_data_url(&bytes);
                return Ok((data_url, false));
            }
        }
    }
    let fallback = default_cover::ensure_default_cover(runtime_dir)?;
    let bytes = std::fs::read(&fallback).map_err(|e| format!("读取默认封面失败: {e}"))?;
    let (data_url, _) = bytes_to_image_data_url(&bytes);
    Ok((data_url, true))
}

fn detect_image_mime_ext(bytes: &[u8]) -> (&'static str, &'static str) {
    if bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" {
        ("image/png", "png")
    } else if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        ("image/jpeg", "jpg")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        ("image/webp", "webp")
    } else if bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
        ("image/gif", "gif")
    } else {
        ("image/png", "png")
    }
}

fn bytes_to_image_data_url(bytes: &[u8]) -> (String, &'static str) {
    let (mime, ext) = detect_image_mime_ext(bytes);
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    (format!("data:{mime};base64,{b64}"), ext)
}
