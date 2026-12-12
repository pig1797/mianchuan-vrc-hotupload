use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuthCache {
    #[serde(rename = "Username", default)]
    pub username: String,
    #[serde(rename = "DisplayName", default)]
    pub display_name: String,
    #[serde(rename = "UserId", default)]
    pub user_id: String,
    #[serde(rename = "Auth", default)]
    pub auth: String,
    #[serde(rename = "TwoFactorAuth", default)]
    pub two_factor_auth: String,
    #[serde(rename = "DeviceId", default)]
    pub device_id: String,
    #[serde(rename = "SavedAtUtc", default)]
    pub saved_at_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResult {
    pub success: bool,
    pub needs_2fa: bool,
    pub two_factor_type: String,
    pub display_name: String,
    pub user_id: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightItem {
    pub level: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PreflightReport {
    pub path: String,
    pub file_size: u64,
    pub uncompressed_size: u64,
    pub unity_version: String,
    pub target_platform: i32,
    pub compression: String,
    pub block_dir_at_end: bool,
    pub blueprint_id: String,
    pub cab_names: Vec<String>,
    pub error_count: usize,
    pub repairable_count: usize,
    pub build_required_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub items: Vec<PreflightItem>,
}

impl PreflightReport {
    pub fn add(&mut self, level: &str, code: &str, msg: impl Into<String>) {
        match level {
            "ERROR" => self.error_count += 1,
            "REPAIRABLE" => self.repairable_count += 1,
            "BUILD_REQUIRED" => self.build_required_count += 1,
            "WARN" => self.warning_count += 1,
            _ => self.info_count += 1,
        }
        self.items.push(PreflightItem {
            level: level.to_string(),
            code: code.to_string(),
            message: msg.into(),
        });
    }

    pub fn is_blocking(&self, allow_old_avatar_id_remains: bool) -> bool {
        if self.error_count > 0 || self.build_required_count > 0 {
            return true;
        }
        if !allow_old_avatar_id_remains {
            return self.repairable_count > 0;
        }
        self.items
            .iter()
            .any(|i| i.level == "REPAIRABLE" && i.code != "OLD_AVATAR_ID_REMAINS")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnityFsDiffSummary {
    pub source_size: u64,
    pub output_size: u64,
    pub source_sha256: String,
    pub output_sha256: String,
    pub source_compression: String,
    pub output_compression: String,
    pub source_block_dir_at_end: bool,
    pub output_block_dir_at_end: bool,
    pub source_dir_count: usize,
    pub output_dir_count: usize,
    pub old_blueprint_id: String,
    pub new_blueprint_id: String,
    pub cab_summary: String,
    pub unity_version: String,
    pub target_platform: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadAvatarRequest {
    pub vrca_path: String,
    pub name: String,
    pub description: String,
    pub image_path: String,
    pub release_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadWorldRequest {
    pub pc_vrcw_path: String,
    pub quest_vrcw_path: String,
    pub name: String,
    pub description: String,
    pub image_path: String,
    pub release_status: String,
    pub world_id: String,
    pub pc_signature_path: String,
    pub quest_signature_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TaskCheckpoint {
    pub task_id: String,
    pub kind: String,
    pub name: String,
    pub platform: String,
    pub source_path: String,
    pub source_sha256: String,
    pub image_path: String,
    pub image_sha256: String,
    pub signature_path: String,
    pub target_id: String,
    pub prepared_bundle_path: String,
    pub prepared_sha256: String,
    pub bundle_file_id: String,
    pub bundle_url: String,
    pub image_file_id: String,
    pub image_url: String,
    pub unity_version: String,
    pub stage: String,
    pub updated_at_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadReceipt {
    pub receipt_id: String,
    pub kind: String,
    pub name: String,
    pub platform: String,
    pub resource_id: String,
    pub bundle_file_id: String,
    pub image_file_id: String,
    pub source_path: String,
    pub source_sha256: String,
    pub source_size: u64,
    pub prepared_sha256: String,
    pub prepared_size: u64,
    pub cover_sha256: String,
    pub unity_version: String,
    pub file_processing_status: String,
    pub security_status_code: i32,
    pub security_analysis: String,
    pub created_at_utc: String,
    pub log_path: String,
    pub receipt_path: String,
    pub diff: Option<UnityFsDiffSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadJobSnapshot {
    pub job_id: String,
    pub kind: String,
    pub name: String,
    pub platform: String,
    pub state: String,
    pub stage: String,
    pub local_progress: u8,
    pub upload_progress: u8,
    pub security_progress: u8,
    pub total_progress: u8,
    pub resource_id: String,
    pub error: String,
    pub log_path: String,
    pub receipt_path: String,
    pub checkpoint_path: String,
    pub started_at: String,
    pub finished_at: String,
    pub resumable: bool,
    #[serde(default)]
    pub image_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VrcaFileEntry {
    pub id: String,
    pub name: String,
    pub extension: String,
    pub version: i32,
    pub created_at: String,
    pub updated_at: String,
    pub url: String,
    pub size_bytes: i64,
    pub avatar_id: String,
    pub avatar_name: String,
    pub description: String,
    pub release_status: String,
    pub image_url: String,
    pub thumbnail_image_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanEntry {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub pc_path: String,
    pub quest_path: String,
    pub cover_path: String,
    pub description_preview: String,
    pub platform_label: String,
    pub size_bytes: u64,
    pub world_id_hint: String,
    pub warning: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldProbeInfo {
    pub path: String,
    pub platform: i32,
    pub platform_name: String,
    pub world_id: String,
    pub unity_version: String,
    pub scene_name: String,
    pub has_embedded_signature: bool,
}
