use crate::default_cover;
use crate::hotswap;
use crate::preflight;
use crate::redact::format_log_entry;
use crate::types::{
    ScanEntry, TaskCheckpoint, UploadAvatarRequest, UploadJobSnapshot, UploadReceipt,
    UploadWorldRequest,
};
use crate::unityfs::{sha256_file, BundleCompression, UnityFsBundle};
use crate::vrc_api::{
    extract_file_id, VrcApiClient, WorldRecordPayload, DEFAULT_UNITY_VERSION, PLATFORM_ANDROID,
    PLATFORM_PC,
};
use crate::world_sign;
use chrono::{Local, Utc};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

pub type EventSink = Arc<dyn Fn(&str, Value) + Send + Sync>;

struct JobEntry {
    snapshot: Mutex<UploadJobSnapshot>,
    cancelled: Arc<AtomicBool>,
    logs: Mutex<Vec<String>>,
    log_file: Mutex<Option<File>>,
}

pub struct PipelineManager {
    runtime_dir: PathBuf,
    api: Arc<VrcApiClient>,
    jobs: Mutex<Vec<Arc<JobEntry>>>,
    sink: Mutex<Option<EventSink>>,
}

impl PipelineManager {
    pub fn new(runtime_dir: PathBuf, api: Arc<VrcApiClient>) -> Self {
        for sub in ["logs", "checkpoints", "receipts", "prepared_cache", "assets"] {
            let _ = fs::create_dir_all(runtime_dir.join(sub));
        }
        Self {
            runtime_dir,
            api,
            jobs: Mutex::new(Vec::new()),
            sink: Mutex::new(None),
        }
    }

    pub fn set_event_sink(&self, sink: EventSink) {
        if let Ok(mut g) = self.sink.lock() {
            *g = Some(sink);
        }
    }

    pub fn runtime_dir(&self) -> &Path {
        &self.runtime_dir
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.runtime_dir.join("logs")
    }

    pub fn receipts_dir(&self) -> PathBuf {
        self.runtime_dir.join("receipts")
    }

    pub fn checkpoints_dir(&self) -> PathBuf {
        self.runtime_dir.join("checkpoints")
    }

    fn emit(&self, event: &str, payload: Value) {
        if let Ok(g) = self.sink.lock() {
            if let Some(sink) = g.as_ref() {
                sink(event, payload);
            }
        }
    }

    pub fn list_jobs(&self) -> Vec<UploadJobSnapshot> {
        self.jobs
            .lock()
            .map(|g| {
                g.iter()
                    .filter_map(|j| j.snapshot.lock().ok().map(|s| s.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get_job_logs(&self, job_id: &str) -> Vec<String> {
        if let Ok(g) = self.jobs.lock() {
            if let Some(job) = g.iter().find(|j| {
                j.snapshot
                    .lock()
                    .map(|s| s.job_id == job_id)
                    .unwrap_or(false)
            }) {
                return job.logs.lock().map(|l| l.clone()).unwrap_or_default();
            }
        }
        Vec::new()
    }

    pub fn cancel_job(&self, job_id: &str) -> Result<(), String> {
        let target = self
            .jobs
            .lock()
            .ok()
            .and_then(|g| {
                g.iter()
                    .find(|j| {
                        j.snapshot
                            .lock()
                            .map(|s| s.job_id == job_id)
                            .unwrap_or(false)
                    })
                    .cloned()
            })
            .ok_or_else(|| format!("未找到任务: {job_id}"))?;
        target.cancelled.store(true, Ordering::Relaxed);
        self.append_log(&target, "[CANCEL] 已请求停止任务...");
        Ok(())
    }

    pub fn list_checkpoints(&self) -> Vec<TaskCheckpoint> {
        let running_ids: std::collections::HashSet<String> = self
            .jobs
            .lock()
            .map(|g| {
                g.iter()
                    .filter_map(|j| {
                        j.snapshot.lock().ok().and_then(|s| {
                            if s.state == "running" {
                                Some(s.job_id.clone())
                            } else {
                                None
                            }
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut out = Vec::new();
        let Ok(rd) = fs::read_dir(self.checkpoints_dir()) else {
            return out;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(text) = fs::read_to_string(&p) {
                if let Ok(cp) = serde_json::from_str::<TaskCheckpoint>(&text) {
                    if running_ids.contains(&cp.task_id) {
                        continue;
                    }
                    out.push(cp);
                }
            }
        }
        out.sort_by(|a, b| b.updated_at_utc.cmp(&a.updated_at_utc));
        out
    }

    pub fn is_job_running(&self, task_id: &str) -> bool {
        self.jobs
            .lock()
            .map(|g| {
                g.iter().any(|j| {
                    j.snapshot
                        .lock()
                        .map(|s| s.job_id == task_id && s.state == "running")
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false)
    }

    pub fn clear_finished_jobs(&self) -> usize {
        if let Ok(mut g) = self.jobs.lock() {
            let before = g.len();
            g.retain(|j| {
                j.snapshot
                    .lock()
                    .map(|s| s.state == "running")
                    .unwrap_or(false)
            });
            before.saturating_sub(g.len())
        } else {
            0
        }
    }

    pub fn delete_checkpoint(&self, task_id: &str) -> Result<(), String> {
        let p = self.checkpoint_path(task_id);
        if p.exists() {
            fs::remove_file(&p).map_err(|e| format!("删除断点失败: {e}"))?;
        }
        Ok(())
    }

    pub fn list_receipts(&self, query: &str) -> Vec<UploadReceipt> {
        let mut out = Vec::new();
        let q = query.trim().to_ascii_lowercase();
        let Ok(rd) = fs::read_dir(self.receipts_dir()) else {
            return out;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(text) = fs::read_to_string(&p) {
                if let Ok(mut rec) = serde_json::from_str::<UploadReceipt>(&text) {
                    if rec.receipt_path.is_empty() {
                        rec.receipt_path = p.display().to_string();
                    }
                    if q.is_empty()
                        || rec.name.to_ascii_lowercase().contains(&q)
                        || rec.resource_id.to_ascii_lowercase().contains(&q)
                        || rec.kind.to_ascii_lowercase().contains(&q)
                        || rec.platform.to_ascii_lowercase().contains(&q)
                    {
                        out.push(rec);
                    }
                }
            }
        }
        out.sort_by(|a, b| b.created_at_utc.cmp(&a.created_at_utc));
        out
    }

    fn checkpoint_path(&self, task_id: &str) -> PathBuf {
        self.checkpoints_dir().join(format!("{task_id}.json"))
    }

    fn save_checkpoint(&self, cp: &TaskCheckpoint) {
        let mut copy = cp.clone();
        copy.updated_at_utc = Utc::now().to_rfc3339();
        if let Ok(json) = serde_json::to_string_pretty(&copy) {
            let _ = fs::write(self.checkpoint_path(&copy.task_id), json);
        }
    }

    fn save_receipt(&self, rec: &mut UploadReceipt) -> Result<PathBuf, String> {
        let path = self.receipts_dir().join(format!("{}.json", rec.receipt_id));
        rec.receipt_path = path.display().to_string();
        let json =
            serde_json::to_string_pretty(rec).map_err(|e| format!("序列化回执失败: {e}"))?;
        fs::write(&path, json).map_err(|e| format!("保存上传回执失败: {e}"))?;
        Ok(path)
    }

    fn create_job(
        &self,
        kind: &str,
        name: &str,
        platform: &str,
        task_id: &str,
        image_path: &Path,
    ) -> Arc<JobEntry> {
        let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
        let log_path = self.logs_dir().join(format!("{kind}-{stamp}-{task_id}.log"));
        let log_file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .ok();
        let snap = UploadJobSnapshot {
            job_id: task_id.to_string(),
            kind: kind.to_string(),
            name: name.to_string(),
            platform: platform.to_string(),
            state: "running".to_string(),
            stage: "准备中".to_string(),
            local_progress: 0,
            upload_progress: 0,
            security_progress: 0,
            total_progress: 0,
            resource_id: String::new(),
            error: String::new(),
            log_path: log_path.display().to_string(),
            receipt_path: String::new(),
            checkpoint_path: self.checkpoint_path(task_id).display().to_string(),
            started_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            finished_at: String::new(),
            resumable: false,
            image_path: image_path.display().to_string(),
        };
        let entry = Arc::new(JobEntry {
            snapshot: Mutex::new(snap.clone()),
            cancelled: Arc::new(AtomicBool::new(false)),
            logs: Mutex::new(Vec::new()),
            log_file: Mutex::new(log_file),
        });
        if let Ok(mut g) = self.jobs.lock() {
            g.retain(|j| {
                j.snapshot
                    .lock()
                    .map(|s| s.job_id != task_id)
                    .unwrap_or(true)
            });
            g.insert(0, entry.clone());
            if g.len() > 100 {
                g.truncate(100);
            }
        }
        self.emit("job_update", json!(snap));
        entry
    }

    fn append_log(&self, job: &Arc<JobEntry>, raw_msg: &str) {
        let line = format_log_entry(raw_msg);
        if let Ok(mut g) = job.logs.lock() {
            g.push(line.clone());
            if g.len() > 2000 {
                let drop_n = g.len() - 2000;
                g.drain(0..drop_n);
            }
        }
        if let Ok(mut fg) = job.log_file.lock() {
            if let Some(f) = fg.as_mut() {
                let _ = writeln!(f, "{line}");
                let _ = f.flush();
            }
        }
        let job_id = job
            .snapshot
            .lock()
            .map(|s| s.job_id.clone())
            .unwrap_or_default();
        self.emit("job_log", json!({ "job_id": job_id, "line": line }));
    }

    fn update_job<F: FnOnce(&mut UploadJobSnapshot)>(&self, job: &Arc<JobEntry>, f: F) {
        let snap = if let Ok(mut g) = job.snapshot.lock() {
            let before = (
                g.state.clone(),
                g.stage.clone(),
                g.local_progress,
                g.upload_progress,
                g.security_progress,
                g.total_progress,
                g.resource_id.clone(),
                g.error.clone(),
            );
            f(&mut g);
            let total = ((g.local_progress as u32 * 45)
                + (g.upload_progress as u32 * 45)
                + (g.security_progress as u32 * 10))
                / 100;
            g.total_progress = total.min(100) as u8;
            if g.state == "completed" {
                g.total_progress = 100;
            }
            let changed = before.0 != g.state
                || before.1 != g.stage
                || before.2 != g.local_progress
                || before.3 != g.upload_progress
                || before.4 != g.security_progress
                || before.5 != g.total_progress
                || before.6 != g.resource_id
                || before.7 != g.error;
            if changed {
                Some(g.clone())
            } else {
                None
            }
        } else {
            None
        };
        if let Some(s) = snap {
            self.emit("job_update", json!(s));
        }
    }

    // =========================================================================
    //  Avatar Upload Pipeline
    // =========================================================================

    pub fn start_avatar_upload(
        self: &Arc<Self>,
        req: UploadAvatarRequest,
        resume_task_id: Option<String>,
    ) -> Result<UploadJobSnapshot, String> {
        let vrca_path = PathBuf::from(req.vrca_path.trim());
        if !vrca_path.exists() {
            return Err("请选择有效的 .vrca 文件。".to_string());
        }
        let name = if req.name.trim().is_empty() {
            vrca_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Avatar")
                .to_string()
        } else {
            req.name.trim().to_string()
        };
        let image_path = if req.image_path.trim().is_empty() {
            default_cover::ensure_default_cover(&self.runtime_dir)?
        } else {
            PathBuf::from(req.image_path.trim())
        };
        default_cover::validate_cover_image(&image_path)?;

        let task_id = resume_task_id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("av_{}", &uuid::Uuid::new_v4().simple().to_string()[..12]));
        if self.is_job_running(&task_id) {
            return Err("该任务正在运行中，请勿重复恢复或启动。".to_string());
        }
        let job = self.create_job("avatar", &name, PLATFORM_PC, &task_id, &image_path);
        self.emit("checkpoints_changed", json!({}));
        let initial_snap = job.snapshot.lock().unwrap().clone();

        let mgr = self.clone();
        let job_clone = job.clone();
        thread::spawn(move || {
            let res = mgr.run_avatar_job(&job_clone, &task_id, &vrca_path, &name, &req, &image_path);
            match res {
                Ok(mut receipt) => {
                    let _ = mgr.save_receipt(&mut receipt);
                    let _ = mgr.delete_checkpoint(&task_id);
                    mgr.update_job(&job_clone, |s| {
                        s.state = "completed".to_string();
                        s.stage = "上传完成，安全分析通过".to_string();
                        s.local_progress = 100;
                        s.upload_progress = 100;
                        s.security_progress = 100;
                        s.resource_id = receipt.resource_id.clone();
                        s.receipt_path = receipt.receipt_path.clone();
                        s.finished_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
                        s.resumable = false;
                    });
                    mgr.emit("receipt_added", json!(receipt));
                }
                Err(err) => {
                    let is_cancel = job_clone.cancelled.load(Ordering::Relaxed)
                        || err.contains("上传任务已停止");
                    mgr.append_log(&job_clone, &format!("[ERROR] {err}"));
                    mgr.update_job(&job_clone, |s| {
                        s.state = if is_cancel { "cancelled" } else { "failed" }.to_string();
                        s.stage = if is_cancel { "已停止" } else { "上传失败" }.to_string();
                        s.error = err;
                        s.finished_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
                        s.resumable = true;
                    });
                    mgr.emit("checkpoints_changed", json!({}));
                }
            }
        });

        Ok(initial_snap)
    }

    fn run_avatar_job(
        &self,
        job: &Arc<JobEntry>,
        task_id: &str,
        vrca_path: &Path,
        name: &str,
        req: &UploadAvatarRequest,
        image_path: &Path,
    ) -> Result<UploadReceipt, String> {
        let cancel = job.cancelled.clone();
        let log = |msg: &str| self.append_log(job, msg);
        let release_status = if req.release_status.trim().is_empty() {
            "private".to_string()
        } else {
            req.release_status.trim().to_string()
        };

        log(&format!("[RUN] Avatar 上传任务开始: {name}"));
        self.update_job(job, |s| {
            s.stage = "核对登录状态".to_string();
            s.local_progress = 3;
        });
        let who = self.api.who_am_i()?;
        if who.is_none() {
            return Err("未登录或登录已过期，请先登录 VRChat 账号。".to_string());
        }

        let source_sha256 = sha256_file(vrca_path)?;
        let source_size = fs::metadata(vrca_path).map(|m| m.len()).unwrap_or(0);
        let cover_sha256 = sha256_file(image_path)?;

        let mut cp = TaskCheckpoint {
            task_id: task_id.to_string(),
            kind: "avatar".to_string(),
            name: name.to_string(),
            platform: PLATFORM_PC.to_string(),
            source_path: vrca_path.display().to_string(),
            source_sha256: source_sha256.clone(),
            image_path: image_path.display().to_string(),
            image_sha256: cover_sha256.clone(),
            stage: "preflight".to_string(),
            ..Default::default()
        };
        self.save_checkpoint(&cp);

        self.update_job(job, |s| {
            s.stage = "源文件安全预检".to_string();
            s.local_progress = 10;
        });
        log("[PREFLIGHT] 上传前快速安全兼容检查...");
        let src_pf = preflight::preflight_avatar(vrca_path, None, true, true);
        if src_pf.is_blocking(false) {
            let detail = summarize_preflight_errors(&src_pf);
            return Err(format!(
                "源文件未通过预检，已停止上传且未创建模型记录: {detail}"
            ));
        }
        let unity_ver = if src_pf.unity_version.is_empty() {
            DEFAULT_UNITY_VERSION.to_string()
        } else {
            preflight::normalize_avatar_unity_version(&src_pf.unity_version)
        };
        self.api.set_context(&unity_ver, PLATFORM_PC);
        cp.unity_version = unity_ver.clone();
        log(&format!("[UPLOAD] 使用 UnityVersion: {unity_ver}"));

        self.update_job(job, |s| {
            s.stage = "预留 Avatar ID".to_string();
            s.local_progress = 15;
        });
        let avatar_id = self.api.create_avatar_record(
            name,
            &req.description,
            &release_status,
            &unity_ver,
            Some(&cancel),
            &log,
        )?;
        log(&format!("[UPLOAD] 预留 avatar id: {avatar_id}"));
        cp.target_id = avatar_id.clone();
        cp.stage = "hotswap".to_string();
        self.save_checkpoint(&cp);

        let swapped =
            std::env::temp_dir().join(format!("mc_av_{}.vrca", uuid::Uuid::new_v4().simple()));
        let mut bundle_file_id = String::new();
        let mut image_file_id = String::new();

        let flow_res = (|| -> Result<UploadReceipt, String> {
            self.update_job(job, |s| {
                s.stage = "本地改写 Blueprint/CAB + LZMA 重打包".to_string();
                s.local_progress = s.local_progress.max(20);
            });
            let on_hs_prog = |p: u8| {
                let mapped = (20 + ((p as u16 * 70) / 100) as u8).min(90);
                self.update_job(job, |s| {
                    if mapped > s.local_progress {
                        s.local_progress = mapped;
                    }
                });
            };
            let hs = hotswap::hotswap_avatar(
                vrca_path,
                &swapped,
                &avatar_id,
                Some(&cancel),
                &log,
                Some(&on_hs_prog),
            )?;

            self.update_job(job, |s| {
                s.stage = "成品包复检".to_string();
                s.local_progress = 93;
            });
            let out_pf = preflight::preflight_avatar(&swapped, Some(&avatar_id), true, false);
            if out_pf.is_blocking(true) {
                let detail = summarize_preflight_errors(&out_pf);
                return Err(format!("改写后成品包未通过复检，已阻止上传: {detail}"));
            }
            self.update_job(job, |s| s.local_progress = 100);

            let bundle_friendly =
                format!("Avatar - {name} - Asset bundle - {unity_ver}_1_{PLATFORM_PC}_release");
            let image_friendly =
                format!("Avatar - {name} - Image - {unity_ver}_1_{PLATFORM_PC}_release");

            self.update_job(job, |s| {
                s.stage = "上传 Avatar Bundle".to_string();
                s.upload_progress = 5;
            });
            let job_for_prog = job.clone();
            let sink_for_prog = self.sink.lock().ok().and_then(|g| g.clone());
            let prog_cb: Arc<dyn Fn(u64, u64) + Send + Sync> = Arc::new(move |done, total| {
                if total > 0 {
                    let pct = 5 + ((done.saturating_mul(75)) / total).min(75) as u8;
                    if let Ok(mut g) = job_for_prog.snapshot.lock() {
                        if pct > g.upload_progress {
                            g.upload_progress = pct;
                            g.total_progress = ((g.local_progress as u32 * 45
                                + g.upload_progress as u32 * 45
                                + g.security_progress as u32 * 10)
                                / 100)
                                .min(100) as u8;
                            if let Some(sink) = &sink_for_prog {
                                sink("job_update", json!(g.clone()));
                            }
                        }
                    }
                }
            });

            let (bfid, bundle_url) = self.api.upload_file(
                &swapped,
                &bundle_friendly,
                Some(cancel.clone()),
                &log,
                Some(prog_cb),
            )?;
            bundle_file_id = bfid;
            cp.bundle_file_id = bundle_file_id.clone();
            cp.bundle_url = bundle_url.clone();
            cp.stage = "upload_image".to_string();
            self.save_checkpoint(&cp);

            self.update_job(job, |s| {
                s.stage = "上传模型封面".to_string();
                s.upload_progress = 85;
            });
            let (ifid, image_url) = self.api.upload_file(
                image_path,
                &image_friendly,
                Some(cancel.clone()),
                &log,
                None,
            )?;
            image_file_id = ifid;
            cp.image_file_id = image_file_id.clone();
            cp.image_url = image_url.clone();
            cp.stage = "submit_record".to_string();
            self.save_checkpoint(&cp);

            self.update_job(job, |s| {
                s.stage = "提交 Avatar 元数据".to_string();
                s.upload_progress = 95;
            });
            self.api.update_avatar_record(
                &avatar_id,
                name,
                &req.description,
                &release_status,
                &bundle_url,
                &image_url,
                &unity_ver,
                Some(&cancel),
                &log,
            )?;
            self.update_job(job, |s| {
                s.upload_progress = 100;
                s.stage = "等待 VRChat 服务器安全分析".to_string();
            });

            let on_sec_prog = |p: u8| {
                self.update_job(job, |s| s.security_progress = p);
            };
            let sec = self.api.wait_for_avatar_security_analysis(
                &bundle_file_id,
                Some(&cancel),
                &log,
                Some(&on_sec_prog),
            )?;
            if sec.security_status_code == 403
                || sec.security_analysis.eq_ignore_ascii_case("forbidden")
            {
                return Err(format!(
                    "VRChat 服务器安全分析拒绝了该模型 (HTTP 403 forbidden): {}",
                    sec.security_message
                ));
            }
            if sec.security_status_code != 200 {
                return Err(format!(
                    "服务器安全分析未返回 HTTP 200，已回滚 (status={} analysis={})",
                    sec.security_status_code, sec.security_analysis
                ));
            }
            log(&format!("[DONE] Avatar 上传完成并验证通过: {avatar_id}"));
            Ok(UploadReceipt {
                receipt_id: format!(
                    "rcpt_av_{}_{}",
                    Local::now().format("%Y%m%d_%H%M%S"),
                    &uuid::Uuid::new_v4().simple().to_string()[..6]
                ),
                kind: "avatar".to_string(),
                name: name.to_string(),
                platform: PLATFORM_PC.to_string(),
                resource_id: avatar_id.clone(),
                bundle_file_id: bundle_file_id.clone(),
                image_file_id: image_file_id.clone(),
                source_path: vrca_path.display().to_string(),
                source_sha256,
                source_size,
                prepared_sha256: hs.diff.output_sha256.clone(),
                prepared_size: hs.diff.output_size,
                cover_sha256,
                unity_version: unity_ver,
                file_processing_status: sec.file_status,
                security_status_code: sec.security_status_code,
                security_analysis: sec.security_analysis,
                created_at_utc: Utc::now().to_rfc3339(),
                log_path: job.snapshot.lock().unwrap().log_path.clone(),
                receipt_path: String::new(),
                diff: Some(hs.diff),
            })
        })();

        let _ = fs::remove_file(&swapped);
        if flow_res.is_err() {
            // Fixed rollback: ignores user cancel flag so remote records are genuinely deleted
            self.api
                .rollback_avatar_and_files(&avatar_id, &image_file_id, &bundle_file_id, &log);
        }
        flow_res
    }

    // =========================================================================
    //  World Upload Pipeline (PC / Quest / Dual + Resumable Checkpoint)
    // =========================================================================

    pub fn start_world_upload(
        self: &Arc<Self>,
        req: UploadWorldRequest,
        resume_checkpoint: Option<TaskCheckpoint>,
    ) -> Result<UploadJobSnapshot, String> {
        let pc_path = non_empty_path(&req.pc_vrcw_path);
        let quest_path = non_empty_path(&req.quest_vrcw_path);
        if pc_path.is_none() && quest_path.is_none() {
            return Err("请至少选择一个 PC 或 Quest .vrcw 文件。".to_string());
        }
        if let Some(p) = &pc_path {
            if !p.exists() {
                return Err(format!("PC 世界文件不存在: {}", p.display()));
            }
        }
        if let Some(p) = &quest_path {
            if !p.exists() {
                return Err(format!("Quest 世界文件不存在: {}", p.display()));
            }
        }

        let explicit_world_id = req.world_id.trim().to_string();
        if !explicit_world_id.is_empty() && !preflight::is_standard_world_id(&explicit_world_id) {
            return Err("指定的 World ID 格式无效，必须为标准 wrld_UUID。".to_string());
        }
        if (!req.pc_signature_path.trim().is_empty() || !req.quest_signature_path.trim().is_empty())
            && explicit_world_id.is_empty()
        {
            return Err("外部世界签名 (.txt) 仅允许在填写已有 World ID 更新世界时使用。".to_string());
        }

        let image_path = if req.image_path.trim().is_empty() {
            default_cover::ensure_default_cover(&self.runtime_dir)?
        } else {
            PathBuf::from(req.image_path.trim())
        };
        default_cover::validate_cover_image(&image_path)?;

        let primary_path = pc_path.as_ref().or(quest_path.as_ref()).unwrap();
        let name = if req.name.trim().is_empty() {
            primary_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("World")
                .to_string()
        } else {
            req.name.trim().to_string()
        };
        let plat_label = match (&pc_path, &quest_path) {
            (Some(_), Some(_)) => "PC + Quest",
            (Some(_), None) => PLATFORM_PC,
            (None, Some(_)) => PLATFORM_ANDROID,
            (None, None) => "",
        };

        let task_id = resume_checkpoint
            .as_ref()
            .map(|c| c.task_id.clone())
            .unwrap_or_else(|| format!("wrld_{}", &uuid::Uuid::new_v4().simple().to_string()[..12]));
        if self.is_job_running(&task_id) {
            return Err("该世界任务正在运行中，请勿重复恢复或启动。".to_string());
        }
        let job = self.create_job("world", &name, plat_label, &task_id, &image_path);
        self.emit("checkpoints_changed", json!({}));
        let initial_snap = job.snapshot.lock().unwrap().clone();

        let mgr = self.clone();
        let job_clone = job.clone();
        thread::spawn(move || {
            let res = mgr.run_world_job(
                &job_clone,
                &task_id,
                &name,
                &req,
                pc_path,
                quest_path,
                &image_path,
                resume_checkpoint,
            );
            match res {
                Ok(mut receipts) => {
                    let mut last_rcpt_path = String::new();
                    let mut res_id = String::new();
                    for rcpt in &mut receipts {
                        let _ = mgr.save_receipt(rcpt);
                        last_rcpt_path = rcpt.receipt_path.clone();
                        res_id = rcpt.resource_id.clone();
                        mgr.emit("receipt_added", json!(rcpt));
                    }
                    let _ = mgr.delete_checkpoint(&task_id);
                    mgr.update_job(&job_clone, |s| {
                        s.state = "completed".to_string();
                        s.stage = "世界上传完成".to_string();
                        s.local_progress = 100;
                        s.upload_progress = 100;
                        s.security_progress = 100;
                        s.resource_id = res_id;
                        s.receipt_path = last_rcpt_path;
                        s.finished_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
                        s.resumable = false;
                    });
                }
                Err(err) => {
                    let is_cancel = job_clone.cancelled.load(Ordering::Relaxed)
                        || err.contains("上传任务已停止");
                    mgr.append_log(&job_clone, &format!("[ERROR] {err}"));
                    mgr.update_job(&job_clone, |s| {
                        s.state = if is_cancel { "cancelled" } else { "failed" }.to_string();
                        s.stage = if is_cancel { "已停止 (可断点续传)" } else { "上传失败 (可断点续传)" }.to_string();
                        s.error = err;
                        s.finished_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
                        s.resumable = true;
                    });
                    mgr.emit("checkpoints_changed", json!({}));
                }
            }
        });

        Ok(initial_snap)
    }

    #[allow(clippy::too_many_arguments)]
    fn run_world_job(
        &self,
        job: &Arc<JobEntry>,
        task_id: &str,
        initial_name: &str,
        req: &UploadWorldRequest,
        pc_path: Option<PathBuf>,
        quest_path: Option<PathBuf>,
        image_path: &Path,
        resume_cp: Option<TaskCheckpoint>,
    ) -> Result<Vec<UploadReceipt>, String> {
        let cancel = job.cancelled.clone();
        let log = |msg: &str| self.append_log(job, msg);
        log(&format!("[RUN] 世界上传任务开始: {initial_name}"));

        let Some((_disp, current_user_id)) = self.api.who_am_i()? else {
            return Err("未登录或登录已过期，请先登录 VRChat 账号。".to_string());
        };

        let mut target_world_id = req.world_id.trim().to_string();
        if target_world_id.is_empty() {
            if let Some(cp) = &resume_cp {
                if preflight::is_standard_world_id(&cp.target_id) {
                    target_world_id = cp.target_id.clone();
                }
            }
        }
        let mut update_existing = !target_world_id.is_empty();
        let mut world_name = initial_name.to_string();
        let mut world_desc = req.description.clone();
        let mut release_status = if req.release_status.trim().is_empty() {
            "private".to_string()
        } else {
            req.release_status.trim().to_string()
        };
        let mut capacity: i64 = 32;
        let mut recommended_capacity: i64 = 16;
        let mut existing_tags: Vec<Value> = Vec::new();

        if update_existing {
            log(&format!("[WORLD] 核对已有世界归属: {target_world_id}"));
            match self.api.get_world(&target_world_id, Some(&cancel), &log) {
                Ok(meta) => {
                    if !meta.author_id.is_empty()
                        && !current_user_id.is_empty()
                        && !meta.author_id.eq_ignore_ascii_case(&current_user_id)
                    {
                        return Err("目标世界不属于当前登录账号，已停止更新。".to_string());
                    }
                    if req.name.trim().is_empty() && !meta.name.is_empty() {
                        world_name = meta.name;
                    }
                    if req.description.trim().is_empty() && !meta.description.is_empty() {
                        world_desc = meta.description;
                    }
                    if req.release_status.trim().is_empty() && !meta.release_status.is_empty() {
                        release_status = meta.release_status;
                    }
                    capacity = meta.capacity;
                    recommended_capacity = meta.recommended_capacity;
                    existing_tags = meta.tags;
                }
                Err(_) if resume_cp.is_some() => {
                    // Resuming a brand-new world that hasn't been POSTed yet
                    update_existing = false;
                }
                Err(e) => return Err(e),
            }
        } else {
            target_world_id = format!("wrld_{}", uuid::Uuid::new_v4());
            log(&format!("[WORLD] 生成新 World ID: {target_world_id}"));
        }

        let mut platforms: Vec<(String, i32, PathBuf, String)> = Vec::new();
        if let Some(p) = pc_path {
            platforms.push((
                PLATFORM_PC.to_string(),
                19,
                p,
                req.pc_signature_path.trim().to_string(),
            ));
        }
        if let Some(p) = quest_path {
            platforms.push((
                PLATFORM_ANDROID.to_string(),
                13,
                p,
                req.quest_signature_path.trim().to_string(),
            ));
        }

        let cover_sha256 = sha256_file(image_path)?;
        let mut shared_image_file_id = resume_cp
            .as_ref()
            .filter(|c| c.image_sha256 == cover_sha256)
            .map(|c| c.image_file_id.clone())
            .unwrap_or_default();
        let mut shared_image_url = String::new();
        if !shared_image_file_id.is_empty() {
            if let Ok(Some(url)) =
                self.api
                    .check_file_complete(&shared_image_file_id, Some(&cancel), &log)
            {
                log(&format!(
                    "[RESUME] 复用已上传完成的封面文件: {shared_image_file_id}"
                ));
                shared_image_url = url;
            } else {
                shared_image_file_id.clear();
            }
        }

        let mut receipts = Vec::new();
        let total_plats = platforms.len();
        for (idx, (plat_str, expected_target_plat, vrcw_path, sig_txt_path)) in
            platforms.into_iter().enumerate()
        {
            let source_sha256 = sha256_file(&vrcw_path)?;
            let source_size = fs::metadata(&vrcw_path).map(|m| m.len()).unwrap_or(0);
            let bundle_meta = UnityFsBundle::inspect(&vrcw_path)?;
            let unity_ver = if !bundle_meta.version_engine.is_empty() {
                bundle_meta.version_engine.clone()
            } else {
                DEFAULT_UNITY_VERSION.to_string()
            };
            self.api.set_context(&unity_ver, &plat_str);

            let prepared_cache_path = self.runtime_dir.join("prepared_cache").join(format!(
                "{}_{}_{}.vrcw",
                &source_sha256[..16.min(source_sha256.len())],
                target_world_id,
                plat_str
            ));

            let mut cp = TaskCheckpoint {
                task_id: task_id.to_string(),
                kind: "world".to_string(),
                name: world_name.clone(),
                platform: plat_str.clone(),
                source_path: vrcw_path.display().to_string(),
                source_sha256: source_sha256.clone(),
                image_path: image_path.display().to_string(),
                image_sha256: cover_sha256.clone(),
                signature_path: sig_txt_path.clone(),
                target_id: target_world_id.clone(),
                prepared_bundle_path: prepared_cache_path.display().to_string(),
                prepared_sha256: resume_cp
                    .as_ref()
                    .filter(|c| c.source_sha256 == source_sha256 && c.platform == plat_str)
                    .map(|c| c.prepared_sha256.clone())
                    .unwrap_or_default(),
                bundle_file_id: resume_cp
                    .as_ref()
                    .filter(|c| c.source_sha256 == source_sha256 && c.platform == plat_str)
                    .map(|c| c.bundle_file_id.clone())
                    .unwrap_or_default(),
                bundle_url: String::new(),
                image_file_id: shared_image_file_id.clone(),
                image_url: shared_image_url.clone(),
                unity_version: unity_ver.clone(),
                stage: "hotswap".to_string(),
                updated_at_utc: String::new(),
            };
            self.save_checkpoint(&cp);

            let mut diff_summary = None;
            let mut prepared_sha256 = String::new();
            let mut reused_prepared = false;
            if prepared_cache_path.exists() && !cp.prepared_sha256.is_empty() {
                if let Ok(actual) = sha256_file(&prepared_cache_path) {
                    if actual == cp.prepared_sha256 {
                        log(&format!(
                            "[RESUME] 命中已准备世界包缓存 ({plat_str})，跳过解包与重打包。"
                        ));
                        prepared_sha256 = actual;
                        reused_prepared = true;
                    }
                }
            }

            if !reused_prepared {
                self.update_job(job, |s| {
                    s.stage = format!("本地改写世界包 ({plat_str} {}/{total_plats})", idx + 1);
                    s.local_progress = 10;
                });
                let on_hs_prog = |p: u8| {
                    let mapped = p.min(98);
                    self.update_job(job, |s| {
                        if mapped > s.local_progress {
                            s.local_progress = mapped;
                        }
                    });
                };
                let hs = hotswap::hotswap_world(
                    &vrcw_path,
                    &prepared_cache_path,
                    &target_world_id,
                    Some(expected_target_plat),
                    Some(BundleCompression::Lz4),
                    Some(&cancel),
                    &log,
                    Some(&on_hs_prog),
                )?;
                prepared_sha256 = hs.diff.output_sha256.clone();
                diff_summary = Some(hs.diff);
                cp.prepared_sha256 = prepared_sha256.clone();
                cp.stage = "upload_bundle".to_string();
                self.save_checkpoint(&cp);
            }
            let prepared_size = fs::metadata(&prepared_cache_path)
                .map(|m| m.len())
                .unwrap_or(0);
            self.update_job(job, |s| s.local_progress = 100);

            // World signature resolution: explicit .txt file OR VRCF footer (never forged)
            let world_sig: Option<String> = if !sig_txt_path.is_empty() {
                let raw = fs::read_to_string(&sig_txt_path)
                    .map_err(|e| format!("读取世界签名文件失败 ({sig_txt_path}): {e}"))?;
                let trimmed = raw.trim().to_string();
                if trimmed.is_empty() {
                    return Err("所选世界签名 .txt 文件为空。".to_string());
                }
                log("[SIGN] 使用用户提供的外部世界签名 (.txt)。");
                Some(trimmed)
            } else {
                match world_sign::extract_world_signature(&prepared_cache_path)? {
                    Some(s) => {
                        log("[SIGN] 已从世界包 VRCF 尾部提取内嵌 worldSignature。");
                        Some(s)
                    }
                    None => {
                        log("[SIGN] 未检测到 VRCF 内嵌签名，将不附带 worldSignature 提交（不伪造签名）。");
                        None
                    }
                }
            };

            let mut bundle_file_id = cp.bundle_file_id.clone();
            let mut bundle_url = String::new();
            if !bundle_file_id.is_empty() {
                if let Ok(Some(u)) =
                    self.api
                        .check_file_complete(&bundle_file_id, Some(&cancel), &log)
                {
                    log(&format!(
                        "[RESUME] 复用已上传完成的世界 Bundle: {bundle_file_id}"
                    ));
                    bundle_url = u;
                } else {
                    bundle_file_id.clear();
                }
            }

            if bundle_url.is_empty() {
                self.update_job(job, |s| {
                    s.stage = format!("上传世界 Bundle ({plat_str})");
                    s.upload_progress = 5;
                });
                let friendly = format!(
                    "World - {world_name} - Asset bundle - {unity_ver}_1_{plat_str}_release"
                );
                let job_for_prog = job.clone();
                let sink_for_prog = self.sink.lock().ok().and_then(|g| g.clone());
                let prog_cb: Arc<dyn Fn(u64, u64) + Send + Sync> = Arc::new(move |done, total| {
                    if total > 0 {
                        let pct = 5 + ((done.saturating_mul(75)) / total).min(75) as u8;
                        if let Ok(mut g) = job_for_prog.snapshot.lock() {
                            if pct > g.upload_progress {
                                g.upload_progress = pct;
                                g.total_progress = ((g.local_progress as u32 * 45
                                    + g.upload_progress as u32 * 45
                                    + g.security_progress as u32 * 10)
                                    / 100)
                                    .min(100) as u8;
                                if let Some(sink) = &sink_for_prog {
                                    sink("job_update", json!(g.clone()));
                                }
                            }
                        }
                    }
                });
                let (bfid, burl) = self.api.upload_file(
                    &prepared_cache_path,
                    &friendly,
                    Some(cancel.clone()),
                    &log,
                    Some(prog_cb),
                )?;
                bundle_file_id = bfid;
                bundle_url = burl;
                cp.bundle_file_id = bundle_file_id.clone();
                cp.bundle_url = bundle_url.clone();
                cp.stage = "upload_image".to_string();
                self.save_checkpoint(&cp);
            }

            if shared_image_url.is_empty() {
                self.update_job(job, |s| {
                    s.stage = "上传世界封面".to_string();
                    s.upload_progress = 85;
                });
                let img_friendly =
                    format!("World - {world_name} - Image - {unity_ver}_1_{plat_str}_release");
                let (ifid, iurl) = self.api.upload_file(
                    image_path,
                    &img_friendly,
                    Some(cancel.clone()),
                    &log,
                    None,
                )?;
                shared_image_file_id = ifid;
                shared_image_url = iurl;
                cp.image_file_id = shared_image_file_id.clone();
                cp.image_url = shared_image_url.clone();
                cp.stage = "submit_record".to_string();
                self.save_checkpoint(&cp);
            }

            self.update_job(job, |s| {
                s.stage = format!("提交世界记录 ({plat_str})");
                s.upload_progress = 95;
            });
            let payload = WorldRecordPayload {
                world_id: target_world_id.clone(),
                update_existing,
                name: world_name.clone(),
                description: world_desc.clone(),
                asset_url: bundle_url.clone(),
                image_url: shared_image_url.clone(),
                tags: existing_tags.clone(),
                release_status: release_status.clone(),
                platform: plat_str.clone(),
                unity_version: unity_ver.clone(),
                capacity,
                recommended_capacity,
                world_signature: world_sig,
            };
            self.api
                .submit_world_record(&payload, Some(&cancel), &log)?;
            // Second platform in a dual upload updates the newly created world record
            update_existing = true;

            self.update_job(job, |s| {
                s.upload_progress = 100;
                s.stage = format!("等待服务器文件处理 ({plat_str})");
            });
            let on_wp = |p: u8| {
                self.update_job(job, |s| s.security_progress = p);
            };
            let file_proc_status = self.api.wait_for_world_file_processing(
                &bundle_file_id,
                Some(&cancel),
                &log,
                Some(&on_wp),
            )?;
            log(&format!(
                "[DONE] 世界平台 {plat_str} 提交完成: {target_world_id} (fileStatus={file_proc_status})"
            ));

            receipts.push(UploadReceipt {
                receipt_id: format!(
                    "rcpt_wrld_{}_{}_{}",
                    plat_str,
                    Local::now().format("%Y%m%d_%H%M%S"),
                    &uuid::Uuid::new_v4().simple().to_string()[..6]
                ),
                kind: "world".to_string(),
                name: world_name.clone(),
                platform: plat_str,
                resource_id: target_world_id.clone(),
                bundle_file_id: extract_file_id(&bundle_url),
                image_file_id: shared_image_file_id.clone(),
                source_path: vrcw_path.display().to_string(),
                source_sha256,
                source_size,
                prepared_sha256,
                prepared_size,
                cover_sha256: cover_sha256.clone(),
                unity_version: unity_ver,
                file_processing_status: file_proc_status,
                security_status_code: 0,
                security_analysis: "not_applicable_for_world".to_string(),
                created_at_utc: Utc::now().to_rfc3339(),
                log_path: job.snapshot.lock().unwrap().log_path.clone(),
                receipt_path: String::new(),
                diff: diff_summary,
            });
            // Clean prepared cache on success to avoid bloating disk
            let _ = fs::remove_file(&prepared_cache_path);
        }

        Ok(receipts)
    }
}

// =========================================================================
//  Folder Scanner (VRCA / VRCW discovery + PC/Quest pairing + Cover/Desc)
// =========================================================================

pub fn scan_folder(root: &Path) -> Result<Vec<ScanEntry>, String> {
    if !root.exists() || !root.is_dir() {
        return Err(format!("文件夹不存在: {}", root.display()));
    }
    let mut files = Vec::new();
    collect_files_recursive(root, 0, 4, &mut files);

    let mut avatars = Vec::new();
    let mut worlds_by_dir: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for p in files {
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "vrca" {
            avatars.push(p);
        } else if ext == "vrcw" {
            let dir = p.parent().unwrap_or(root).to_path_buf();
            worlds_by_dir.entry(dir).or_default().push(p);
        }
    }

    let mut results = Vec::new();
    let mut seq = 0usize;

    for p in avatars {
        seq += 1;
        let dir = p.parent().unwrap_or(root);
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Avatar")
            .to_string();
        let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        let cover = find_nearby_cover(dir, &stem);
        let desc = find_nearby_description(dir, &stem);
        let warning = match UnityFsBundle::inspect(&p) {
            Ok(_) => String::new(),
            Err(e) => format!("UnityFS 读取警告: {e}"),
        };
        results.push(ScanEntry {
            id: format!("scan_{seq}"),
            kind: "avatar".to_string(),
            name: stem,
            pc_path: p.display().to_string(),
            quest_path: String::new(),
            cover_path: cover,
            description_preview: desc,
            platform_label: "PC (Avatar)".to_string(),
            size_bytes: size,
            world_id_hint: String::new(),
            warning,
        });
    }

    for (dir, world_files) in worlds_by_dir {
        let mut grouped: HashMap<String, (Option<PathBuf>, Option<PathBuf>, String)> =
            HashMap::new();
        for wf in world_files {
            let stem = wf
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("World")
                .to_string();
            let lower = stem.to_ascii_lowercase();
            let is_quest = lower.contains("quest") || lower.contains("android");
            let base_key = normalize_world_pair_key(&stem);
            let entry = grouped
                .entry(base_key.clone())
                .or_insert_with(|| (None, None, stem.clone()));
            if is_quest {
                if entry.1.is_none() {
                    entry.1 = Some(wf);
                } else {
                    seq += 1;
                    results.push(build_world_scan_entry(seq, &dir, None, Some(wf)));
                }
            } else if entry.0.is_none() {
                entry.0 = Some(wf);
            } else {
                seq += 1;
                results.push(build_world_scan_entry(seq, &dir, Some(wf), None));
            }
        }
        for (_k, (pc, quest, _name)) in grouped {
            seq += 1;
            results.push(build_world_scan_entry(seq, &dir, pc, quest));
        }
    }

    results.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.cmp(&b.name)));
    Ok(results)
}

fn build_world_scan_entry(
    seq: usize,
    dir: &Path,
    pc: Option<PathBuf>,
    quest: Option<PathBuf>,
) -> ScanEntry {
    let primary = pc.as_ref().or(quest.as_ref()).unwrap();
    let stem = primary
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("World")
        .to_string();
    let display_name = normalize_world_pair_key(&stem);
    let display_name = if display_name.is_empty() {
        stem.clone()
    } else {
        display_name
    };
    let size = pc
        .as_ref()
        .and_then(|p| fs::metadata(p).ok())
        .map(|m| m.len())
        .unwrap_or(0)
        + quest
            .as_ref()
            .and_then(|p| fs::metadata(p).ok())
            .map(|m| m.len())
            .unwrap_or(0);
    let platform_label = match (&pc, &quest) {
        (Some(_), Some(_)) => "PC + Quest",
        (Some(_), None) => "PC (World)",
        (None, Some(_)) => "Quest (World)",
        (None, None) => "",
    };
    let world_id_hint = extract_world_id_hint(&stem);
    ScanEntry {
        id: format!("scan_{seq}"),
        kind: "world".to_string(),
        name: display_name,
        pc_path: pc.map(|p| p.display().to_string()).unwrap_or_default(),
        quest_path: quest.map(|p| p.display().to_string()).unwrap_or_default(),
        cover_path: find_nearby_cover(dir, &stem),
        description_preview: find_nearby_description(dir, &stem),
        platform_label: platform_label.to_string(),
        size_bytes: size,
        world_id_hint,
        warning: String::new(),
    }
}

fn collect_files_recursive(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>) {
    if depth > max_depth {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(
                name.as_str(),
                "_runtime" | "temp" | "library" | ".git" | "node_modules" | "target"
            ) {
                continue;
            }
            collect_files_recursive(&p, depth + 1, max_depth, out);
        } else {
            out.push(p);
        }
    }
}

fn find_nearby_cover(dir: &Path, stem: &str) -> String {
    let exts = ["png", "jpg", "jpeg", "webp"];
    for ext in exts {
        let exact = dir.join(format!("{stem}.{ext}"));
        if exact.exists() {
            return exact.display().to_string();
        }
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return String::new();
    };
    let mut fallback = String::new();
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !exts.contains(&ext.as_str()) {
            continue;
        }
        let fname = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if fname.contains("cover") || fname.contains("thumb") || fname.contains("封面") {
            return p.display().to_string();
        }
        if fallback.is_empty() {
            fallback = p.display().to_string();
        }
    }
    fallback
}

fn find_nearby_description(dir: &Path, stem: &str) -> String {
    let candidates = [
        dir.join(format!("{stem}.txt")),
        dir.join("description.txt"),
        dir.join("desc.txt"),
        dir.join("简介.txt"),
    ];
    for c in candidates {
        if c.exists() {
            if let Ok(text) = fs::read_to_string(&c) {
                let t = text.trim();
                if !t.is_empty() {
                    return t.chars().take(180).collect();
                }
            }
        }
    }
    String::new()
}

fn normalize_world_pair_key(stem: &str) -> String {
    let mut s = stem.to_string();
    for token in [
        "_android", "-android", "(android)", " android", "_quest", "-quest", "(quest)", " quest",
        "_windows", "-windows", "_pc", "-pc", "(pc)", " pc",
    ] {
        let lower = s.to_ascii_lowercase();
        if let Some(idx) = lower.find(token) {
            s.replace_range(idx..idx + token.len(), "");
        }
    }
    s.trim().trim_matches(|c| c == '_' || c == '-').to_string()
}

fn extract_world_id_hint(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let Some(idx) = lower.find("wrld_") else {
        return String::new();
    };
    if idx + 41 <= text.len() {
        let cand = &text[idx..idx + 41];
        if preflight::is_standard_world_id(cand) {
            return cand.to_string();
        }
    }
    String::new()
}

fn non_empty_path(s: &str) -> Option<PathBuf> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(PathBuf::from(t))
    }
}

fn summarize_preflight_errors(report: &crate::types::PreflightReport) -> String {
    let msgs: Vec<String> = report
        .items
        .iter()
        .filter(|i| matches!(i.level.as_str(), "ERROR" | "BUILD_REQUIRED" | "REPAIRABLE"))
        .take(4)
        .map(|i| format!("[{}] {}", i.code, i.message))
        .collect();
    if msgs.is_empty() {
        "未知预检阻断项".to_string()
    } else {
        msgs.join("; ")
    }
}

