use crate::cab_patch::find_cab_names;
use crate::serialized_file::SerializedAssetFile;
use crate::typetree::TtValue;
use crate::types::PreflightReport;
use crate::unityfs::{BundleCompression, UnityFsBundle};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

pub const MAX_INPUT_BYTES: u64 = 600 * 1024 * 1024;
pub const MAX_DOWNLOAD_BYTES: u64 = 200 * 1024 * 1024;
pub const MAX_UNCOMPRESSED_BYTES: u64 = 500 * 1024 * 1024;
pub const WARN_UNCOMPRESSED_BYTES: u64 = 450 * 1024 * 1024;
pub const EXPECTED_UNITY_VERSION: &str = "2022.3.22f1";
pub const EXPECTED_PC_PLATFORM: i32 = 19;

pub fn normalize_avatar_unity_version(ver: &str) -> String {
    let t = ver.trim();
    if t.is_empty() {
        return EXPECTED_UNITY_VERSION.to_string();
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("2022.3.22f2") {
        return EXPECTED_UNITY_VERSION.to_string();
    }
    t.to_string()
}

pub fn is_standard_avatar_id(value: &str) -> bool {
    if value.len() != 41 || !value[..5].eq_ignore_ascii_case("avtr_") {
        return false;
    }
    uuid::Uuid::parse_str(&value[5..]).is_ok()
}

pub fn is_standard_world_id(value: &str) -> bool {
    if value.len() != 41 || !value[..5].eq_ignore_ascii_case("wrld_") {
        return false;
    }
    uuid::Uuid::parse_str(&value[5..]).is_ok()
}

pub fn scan_ascii_ids_in_file(path: &Path, prefix: &str) -> Vec<String> {
    let Ok(mut f) = File::open(path) else {
        return Vec::new();
    };
    let pref_b = prefix.as_bytes();
    let mut found = BTreeSet::new();
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    let mut tail: Vec<u8> = Vec::new();
    loop {
        let Ok(n) = f.read(&mut buf) else { break };
        if n == 0 {
            break;
        }
        let mut combined = Vec::with_capacity(tail.len() + n);
        combined.extend_from_slice(&tail);
        combined.extend_from_slice(&buf[..n]);
        let mut i = 0;
        while i + 41 <= combined.len() {
            if combined[i..i + 5].eq_ignore_ascii_case(pref_b) {
                if let Ok(s) = std::str::from_utf8(&combined[i..i + 41]) {
                    let valid = if prefix.eq_ignore_ascii_case("avtr_") {
                        is_standard_avatar_id(s)
                    } else {
                        is_standard_world_id(s)
                    };
                    if valid {
                        found.insert(s.to_ascii_lowercase());
                        i += 41;
                        continue;
                    }
                }
            }
            i += 1;
        }
        let keep = combined.len().min(48);
        tail.clear();
        tail.extend_from_slice(&combined[combined.len() - keep..]);
    }
    found.into_iter().collect()
}

fn format_bytes(b: u64) -> String {
    if b >= 1024 * 1024 {
        format!("{:.2} MB ({b} B)", b as f64 / (1024.0 * 1024.0))
    } else if b >= 1024 {
        format!("{:.1} KB ({b} B)", b as f64 / 1024.0)
    } else {
        format!("{b} B")
    }
}

pub fn preflight_avatar(
    path: &Path,
    expected_avatar_id: Option<&str>,
    quick: bool,
    input_mode: bool,
) -> PreflightReport {
    let mut report = PreflightReport {
        path: path.display().to_string(),
        ..Default::default()
    };

    if !path.exists() {
        report.add("ERROR", "FILE_MISSING", format!("找不到 VRCA 文件: {}", path.display()));
        return report;
    }
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) => {
            report.add("ERROR", "IO_ERROR", format!("读取文件属性失败: {e}"));
            return report;
        }
    };
    report.file_size = meta.len();

    let limit = if input_mode { MAX_INPUT_BYTES } else { MAX_DOWNLOAD_BYTES };
    report.add(
        "INFO",
        "SIZE_STAGE",
        if input_mode {
            "本地输入准入；最终包仍需满足 PC 200MB 下载 / 500MB 解压限制。"
        } else {
            "最终上传产物；PC 200MB 下载 / 500MB 解压限制。"
        },
    );
    report.add(
        "INFO",
        "FILE_SIZE",
        format!(
            "{}{}",
            if input_mode { "输入文件大小: " } else { "下载大小: " },
            format_bytes(meta.len())
        ),
    );
    if meta.len() > limit {
        report.add(
            "ERROR",
            if input_mode { "INPUT_SIZE_LIMIT" } else { "DOWNLOAD_SIZE_LIMIT" },
            if input_mode {
                format!("输入超过本地 600MB 处理限额: {}", format_bytes(meta.len()))
            } else {
                format!("最终包超过 PC 200MB 下载限制: {}", format_bytes(meta.len()))
            },
        );
        return report;
    }
    if meta.len() > limit * 9 / 10 {
        report.add(
            "WARN",
            if input_mode { "INPUT_SIZE_NEAR_LIMIT" } else { "DOWNLOAD_SIZE_NEAR_LIMIT" },
            format!("文件接近当前阶段限额: {}", format_bytes(meta.len())),
        );
    }

    if !path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("vrca"))
        .unwrap_or(false)
    {
        report.add("WARN", "EXTENSION", "文件扩展名不是 .vrca");
    }

    let bundle = match UnityFsBundle::inspect(path) {
        Ok(b) => b,
        Err(e) => {
            report.add("ERROR", "UNITYFS_INVALID", e);
            return report;
        }
    };

    let uncompressed = bundle.total_uncompressed_size();
    let compression = bundle.primary_compression();
    report.uncompressed_size = uncompressed;
    report.unity_version = bundle.version_engine.clone();
    report.compression = compression.name().to_string();
    report.block_dir_at_end = bundle.block_dir_at_end();
    for n in &bundle.nodes {
        for c in find_cab_names(n.name.as_bytes()) {
            if !report.cab_names.contains(&c) {
                report.cab_names.push(c);
            }
        }
    }

    report.add(
        "INFO",
        "BUNDLE_HEADER",
        format!("HeaderVersion={}, EngineVersion={}", bundle.format_version, bundle.version_engine),
    );
    report.add(
        "INFO",
        "COMPRESSION",
        format!(
            "Compression={}, BlockDirAtEnd={}, Flags={}",
            compression.name(),
            bundle.block_dir_at_end(),
            bundle.header_flags
        ),
    );
    report.add(
        "INFO",
        "UNCOMPRESSED_SIZE",
        format!("估算解压后大小: {}", format_bytes(uncompressed)),
    );

    if uncompressed > MAX_UNCOMPRESSED_BYTES {
        report.add(
            "ERROR",
            "UNCOMPRESSED_SIZE_LIMIT",
            format!("解压后超过 PC 500MB 限制: {}", format_bytes(uncompressed)),
        );
        return report;
    } else if uncompressed > WARN_UNCOMPRESSED_BYTES {
        report.add(
            "WARN",
            "UNCOMPRESSED_SIZE_NEAR_LIMIT",
            format!("解压后大小接近 PC 500MB 限制: {}", format_bytes(uncompressed)),
        );
    }

    if !input_mode {
        if bundle.blocks.iter().any(|b| (b.flags & 0x3F) != 1) {
            report.add(
                "ERROR",
                "OUTPUT_COMPRESSION",
                "最终上传产物必须全部使用标准 LZMA 数据块，不能包含 LZ4 或未压缩块。",
            );
            return report;
        }
    }

    if !bundle.version_engine.is_empty()
        && !bundle.version_engine.eq_ignore_ascii_case(EXPECTED_UNITY_VERSION)
    {
        report.add(
            "WARN",
            "UNITY_HEADER_VERSION",
            format!(
                "Bundle EngineVersion 与当前 SDK 目标不一致: {} != {}",
                bundle.version_engine, EXPECTED_UNITY_VERSION
            ),
        );
    }

    match compression {
        BundleCompression::None => {
            report.add("WARN", "COMPRESSION_NONE", "Bundle 未压缩，重打包时将使用标准 LZMA 压缩。");
        }
        BundleCompression::Lz4 | BundleCompression::Lz4Hc => {
            report.add("WARN", "COMPRESSION_LZ4", "输入 Bundle 为 LZ4，上传前将自动转为标准 LZMA。");
        }
        BundleCompression::Lzma => {}
    }

    if let Some(expected) = expected_avatar_id.filter(|s| !s.is_empty()) {
        let ids = scan_ascii_ids_in_file(path, "avtr_");
        if ids.is_empty() {
            report.add(
                "INFO",
                "AVATAR_ID_SCAN_EMPTY",
                "压缩 bundle 字节中未直接扫到明文 avtr_（LZMA 压缩下属正常现象）。",
            );
        } else {
            report.add("INFO", "AVATAR_IDS", format!("扫描到 Avatar ID: {}", ids.join(", ")));
            if !ids.iter().any(|x| x.eq_ignore_ascii_case(expected)) {
                report.add(
                    "REPAIRABLE",
                    "EXPECTED_AVATAR_MISSING",
                    format!("bundle 内未确认目标 Avatar ID: {expected}"),
                );
            }
            for id in &ids {
                if !id.eq_ignore_ascii_case(expected) {
                    report.add(
                        "REPAIRABLE",
                        "OLD_AVATAR_ID_REMAINS",
                        format!("bundle 内仍残留其他 Avatar ID: {id}"),
                    );
                }
            }
        }
    }

    if !quick {
        run_full_avatar_asset_checks(path, &bundle, expected_avatar_id, &mut report);
    } else {
        report.add("INFO", "QUICK_MODE", "快速模式已跳过完整资产树扫描。");
    }

    report
}

fn run_full_avatar_asset_checks(
    path: &Path,
    bundle: &UnityFsBundle,
    expected_avatar: Option<&str>,
    report: &mut PreflightReport,
) {
    let tmp_payload = std::env::temp_dir().join(format!(
        "mc_preflight_{}.payload",
        uuid::Uuid::new_v4().simple()
    ));
    let res = (|| -> Result<(), String> {
        bundle.unpack_payload_to_file(path, &tmp_payload, None, None)?;
        let node0 = bundle.nodes.first().ok_or("Bundle 无目录节点")?;
        let raw0 = UnityFsBundle::read_node_from_payload(&tmp_payload, node0)?;
        let sf = SerializedAssetFile::parse(node0.index, node0.name.clone(), raw0)?;

        report.target_platform = sf.target_platform;
        if !sf.unity_version.is_empty() {
            report.unity_version = sf.unity_version.clone();
        }
        report.add(
            "INFO",
            "ASSETS_METADATA",
            format!(
                "UnityVersion={}, TargetPlatform={}, Objects={}",
                sf.unity_version,
                sf.target_platform,
                sf.object_order.len()
            ),
        );
        if sf.target_platform != EXPECTED_PC_PLATFORM {
            report.add(
                "ERROR",
                "TARGET_PLATFORM",
                format!("目标平台不是 StandaloneWindows64 (19): {}", sf.target_platform),
            );
        }

        let mut bp_ids = BTreeSet::new();
        let mut pipeline_count = 0usize;
        let mut completed_ok = 0usize;
        let mut completed_zero = 0usize;

        for info in sf.assets_of_class(114) {
            let Ok(val) = sf.read_object_filtered(info, &["blueprintId", "completedSDKPipeline"]) else {
                continue;
            };
            let Some(bp) = val.get("blueprintId").and_then(|v| v.as_str()) else {
                continue;
            };
            pipeline_count += 1;
            if !bp.is_empty() {
                bp_ids.insert(bp);
            }
            if let Some(cp) = val.get("completedSDKPipeline").and_then(|v| v.as_i64()) {
                if cp == 1 {
                    completed_ok += 1;
                } else {
                    completed_zero += 1;
                }
            }
        }

        if pipeline_count == 0 {
            report.add("ERROR", "PIPELINE_MANAGER_MISSING", "未找到 VRCSDKPipelineManager / blueprintId。");
        } else {
            let joined: Vec<String> = bp_ids.iter().cloned().collect();
            if let Some(first) = joined.first() {
                report.blueprint_id = first.clone();
            }
            report.add(
                "INFO",
                "PIPELINE_MANAGER",
                format!("PipelineManager 数量={pipeline_count}, blueprintId={}", joined.join(", ")),
            );
        }
        if bp_ids.is_empty() {
            report.add("ERROR", "BLUEPRINT_ID_EMPTY", "PipelineManager 的 blueprintId 为空。");
        } else if bp_ids.len() > 1 {
            report.add(
                "WARN",
                "MULTIPLE_BLUEPRINT_IDS",
                format!(
                    "存在多个不同 blueprintId: {}",
                    bp_ids.iter().cloned().collect::<Vec<_>>().join(", ")
                ),
            );
        }
        if let Some(exp) = expected_avatar.filter(|s| !s.is_empty()) {
            if bp_ids.len() == 1 && !bp_ids.iter().any(|x| x.eq_ignore_ascii_case(exp)) {
                report.add(
                    "ERROR",
                    "PIPELINE_BLUEPRINT_MISMATCH",
                    format!("PipelineManager blueprintId 与目标不一致: != {exp}"),
                );
            }
        }
        if completed_zero > 0 {
            report.add(
                "BUILD_REQUIRED",
                "SDK_PIPELINE_NOT_COMPLETED",
                "原始包 completedSDKPipeline=0，不是官方 SDK 完整构建状态。",
            );
        } else if completed_ok > 0 {
            report.add("INFO", "SDK_PIPELINE_COMPLETED", format!("completedSDKPipeline=1 数量={completed_ok}"));
        }

        // Count asset string avatar id references
        let mut id_counts: BTreeMap<String, usize> = BTreeMap::new();
        for &pid in &sf.object_order {
            let info = &sf.objects[&pid];
            if let Ok(val) = sf.read_object(info) {
                scan_tt_for_avatar_ids(&val, &mut id_counts);
            }
        }
        if !id_counts.is_empty() {
            let summary: Vec<String> = id_counts.iter().map(|(k, v)| format!("{k}({v})")).collect();
            report.add("INFO", "ASSET_STRING_AVATAR_IDS", format!("资产树字符串引用: {}", summary.join(", ")));
            if let Some(exp) = expected_avatar.filter(|s| !s.is_empty()) {
                for (k, v) in &id_counts {
                    if !k.eq_ignore_ascii_case(exp) {
                        report.add(
                            "REPAIRABLE",
                            "OLD_AVATAR_ID_REMAINS",
                            format!("资产树保留引用 {k} count={v}"),
                        );
                    }
                }
            }
        }
        Ok(())
    })();
    let _ = fs::remove_file(&tmp_payload);
    if let Err(e) = res {
        report.add("ERROR", "FULL_SCAN_ERROR", e);
    }
}

fn scan_tt_for_avatar_ids(val: &TtValue, counts: &mut BTreeMap<String, usize>) {
    match val {
        TtValue::Str(raw) => {
            let s = String::from_utf8_lossy(raw);
            let bytes = s.as_bytes();
            let mut i = 0;
            while i + 41 <= bytes.len() {
                if bytes[i..i + 5].eq_ignore_ascii_case(b"avtr_") {
                    if let Ok(sub) = std::str::from_utf8(&bytes[i..i + 41]) {
                        if is_standard_avatar_id(sub) {
                            *counts.entry(sub.to_ascii_lowercase()).or_insert(0) += 1;
                            i += 41;
                            continue;
                        }
                    }
                }
                i += 1;
            }
        }
        TtValue::Pair(p) => {
            scan_tt_for_avatar_ids(&p.0, counts);
            scan_tt_for_avatar_ids(&p.1, counts);
        }
        TtValue::Array(items) => {
            for item in items {
                scan_tt_for_avatar_ids(item, counts);
            }
        }
        TtValue::Object(fields) => {
            for (_, v) in fields {
                scan_tt_for_avatar_ids(v, counts);
            }
        }
        _ => {}
    }
}
