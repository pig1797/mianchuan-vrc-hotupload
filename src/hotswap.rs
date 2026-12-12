use crate::cab_patch;
use crate::preflight::{is_standard_avatar_id, is_standard_world_id, normalize_avatar_unity_version};
use crate::serialized_file::SerializedAssetFile;
use crate::typetree::TtValue;
use crate::types::{UnityFsDiffSummary, WorldProbeInfo};
use crate::unityfs::{sha256_file, BundleCompression, UnityFsBundle};
use crate::world_sign;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone)]
struct AssetBundleCandidate {
    path_id: i64,
    name: String,
}

#[derive(Debug, Clone)]
struct PipelineCandidate {
    path_id: i64,
    blueprint_id: String,
    game_object_path_id: i64,
    game_object_name: String,
    has_descriptor: bool,
    is_root_object: bool,
    matching_bundles: Vec<AssetBundleCandidate>,
}

#[derive(Debug, Clone)]
struct PipelineSelection {
    pipeline: PipelineCandidate,
    asset_bundle: AssetBundleCandidate,
}

pub struct HotswapOutcome {
    pub diff: UnityFsDiffSummary,
    pub unity_version: String,
    pub target_platform: i32,
    pub old_blueprint_id: String,
    pub new_blueprint_id: String,
}

fn is_resource_entry(name: &str) -> bool {
    let norm = name.replace('\\', "/").to_ascii_lowercase();
    norm.starts_with("gi/") || norm.ends_with(".ress") || norm.ends_with(".resource")
}

fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    if haystack.is_empty() || needle.is_empty() {
        return false;
    }
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

fn replace_ordinal_ignore_case(text: &str, old_val: &str, new_val: &str) -> (String, usize) {
    if text.is_empty() || old_val.is_empty() {
        return (text.to_string(), 0);
    }
    let lower = text.to_ascii_lowercase();
    let needle = old_val.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut idx = 0usize;
    let mut count = 0usize;
    while let Some(rel) = lower[idx..].find(&needle) {
        let pos = idx + rel;
        out.push_str(&text[idx..pos]);
        out.push_str(new_val);
        idx = pos + old_val.len();
        count += 1;
    }
    out.push_str(&text[idx..]);
    (out, count)
}

fn looks_like_avatar_descriptor(val: &TtValue) -> bool {
    let keys = [
        "lipSync",
        "VisemeSkinnedMesh",
        "MouthOpenBlendShapeName",
        "baseAnimationLayers",
        "specialAnimationLayers",
        "customEyeLookSettings",
    ];
    let score = keys.iter().filter(|k| val.get(k).is_some()).count();
    score >= 4
}

fn find_authoritative_avatar_pipeline(sf: &SerializedAssetFile) -> Result<PipelineSelection, String> {
    let mut go_names: HashMap<i64, String> = HashMap::new();
    for info in sf.assets_of_class(1) {
        if let Ok(val) = sf.read_object_filtered(info, &["m_Name"]) {
            if let Some(nm) = val.get("m_Name").and_then(|v| v.as_str()) {
                go_names.insert(info.path_id, nm);
            }
        }
    }

    let mut root_gos: HashSet<i64> = HashSet::new();
    for info in sf.assets_of_class(4) {
        if let Ok(val) = sf.read_object_filtered(info, &["m_GameObject", "m_Father"]) {
            let go_pid = val.get("m_GameObject").and_then(|v| v.local_pptr()).unwrap_or(0);
            let father_pid = val.get("m_Father").and_then(|v| v.local_pptr()).unwrap_or(-1);
            if go_pid != 0 && father_pid == 0 {
                root_gos.insert(go_pid);
            }
        }
    }

    let mut descriptor_gos: HashSet<i64> = HashSet::new();
    for info in sf.assets_of_class(114) {
        let Ok(val) = sf.read_object_filtered(
            info,
            &[
                "m_GameObject",
                "lipSync",
                "VisemeSkinnedMesh",
                "MouthOpenBlendShapeName",
                "baseAnimationLayers",
                "specialAnimationLayers",
                "customEyeLookSettings",
            ],
        ) else {
            continue;
        };
        if looks_like_avatar_descriptor(&val) {
            if let Some(go_pid) = val.get("m_GameObject").and_then(|v| v.local_pptr()) {
                if go_pid != 0 {
                    descriptor_gos.insert(go_pid);
                }
            }
        }
    }

    let mut bundles: Vec<AssetBundleCandidate> = Vec::new();
    for info in sf.assets_of_class(142) {
        if let Ok(val) = sf.read_object_filtered(info, &["m_Name", "m_AssetBundleName"]) {
            let mut name = val
                .get("m_AssetBundleName")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            if name.is_empty() {
                name = val.get("m_Name").and_then(|v| v.as_str()).unwrap_or_default();
            }
            if !name.is_empty() {
                bundles.push(AssetBundleCandidate {
                    path_id: info.path_id,
                    name,
                });
            }
        }
    }

    let mut candidates: Vec<PipelineCandidate> = Vec::new();
    for info in sf.assets_of_class(114) {
        let Ok(val) = sf.read_object_filtered(info, &["m_GameObject", "blueprintId"]) else {
            continue;
        };
        let Some(bp) = val.get("blueprintId").and_then(|v| v.as_str()) else {
            continue;
        };
        if !is_standard_avatar_id(&bp) {
            continue;
        }
        let go_pid = val.get("m_GameObject").and_then(|v| v.local_pptr()).unwrap_or(0);
        let go_name = go_names.get(&go_pid).cloned().unwrap_or_default();
        let matching_bundles: Vec<AssetBundleCandidate> = bundles
            .iter()
            .filter(|b| contains_ignore_case(&b.name, &bp))
            .cloned()
            .collect();
        candidates.push(PipelineCandidate {
            path_id: info.path_id,
            blueprint_id: bp,
            game_object_path_id: go_pid,
            game_object_name: go_name,
            has_descriptor: descriptor_gos.contains(&go_pid),
            is_root_object: root_gos.contains(&go_pid),
            matching_bundles,
        });
    }

    let descriptor_matches: Vec<&PipelineCandidate> =
        candidates.iter().filter(|c| c.has_descriptor).collect();
    let mut selected: Option<&PipelineCandidate> = if descriptor_matches.len() == 1 {
        Some(descriptor_matches[0])
    } else {
        None
    };
    if selected.is_none() && descriptor_matches.len() > 1 {
        let db: Vec<&PipelineCandidate> = descriptor_matches
            .iter()
            .copied()
            .filter(|c| c.matching_bundles.len() == 1)
            .collect();
        if db.len() == 1 {
            selected = Some(db[0]);
        }
    }
    if selected.is_none() && descriptor_matches.is_empty() {
        let bm: Vec<&PipelineCandidate> = candidates
            .iter()
            .filter(|c| c.matching_bundles.len() == 1)
            .collect();
        if bm.len() == 1
            && (bm[0].is_root_object || contains_ignore_case(&bm[0].game_object_name, &bm[0].blueprint_id))
        {
            selected = Some(bm[0]);
        }
    }
    if selected.is_none() && candidates.len() == 1 && candidates[0].matching_bundles.len() == 1 {
        selected = Some(&candidates[0]);
    }

    let sel = selected.ok_or_else(|| {
        format!(
            "无法唯一确定根部 Avatar PipelineManager (candidates={}, descriptors={}, bundles={})",
            candidates.len(),
            descriptor_gos.len(),
            bundles.len()
        )
    })?;
    if sel.matching_bundles.len() != 1 {
        return Err(format!(
            "权威 PipelineManager 未映射到唯一的 AssetBundle (matches={})",
            sel.matching_bundles.len()
        ));
    }

    Ok(PipelineSelection {
        pipeline: sel.clone(),
        asset_bundle: sel.matching_bundles[0].clone(),
    })
}

fn derive_root_prefab_name(asset_bundle_name: &str, old_id: &str, new_id: &str) -> Result<String, String> {
    let (replaced, _) = replace_ordinal_ignore_case(asset_bundle_name, old_id, new_id);
    let norm = replaced.replace('\\', "/");
    let leaf = norm.rsplit('/').next().unwrap_or(&norm);
    let suffix = ".prefab.unity3d";
    let trimmed = if leaf.len() >= suffix.len() && leaf[leaf.len() - suffix.len()..].eq_ignore_ascii_case(suffix) {
        &leaf[..leaf.len() - suffix.len()]
    } else {
        leaf
    };
    if trimmed.is_empty() || !contains_ignore_case(trimmed, new_id) {
        return Err("关联的 AssetBundle 名称无法推导出目标根 Prefab 名称".to_string());
    }
    Ok(trimmed.to_string())
}

fn set_string_field(obj: &mut TtValue, field_name: &str, new_val: &str) -> Result<(), String> {
    let f = obj
        .get_mut(field_name)
        .ok_or_else(|| format!("缺少字段 {field_name}"))?;
    match f.unwrap_data_mut() {
        TtValue::Str(raw) => {
            *raw = new_val.as_bytes().to_vec();
            Ok(())
        }
        _ => Err(format!("字段 {field_name} 不是字符串类型")),
    }
}

fn replace_strings_recursive(val: &mut TtValue, old_id: &str, new_id: &str, changed: &mut usize) {
    match val {
        TtValue::Str(raw) => {
            if let Ok(s) = std::str::from_utf8(raw) {
                if contains_ignore_case(s, old_id) {
                    let (replaced, cnt) = replace_ordinal_ignore_case(s, old_id, new_id);
                    if cnt > 0 {
                        *raw = replaced.into_bytes();
                        *changed += 1;
                    }
                }
            }
        }
        TtValue::Pair(p) => {
            replace_strings_recursive(&mut p.0, old_id, new_id, changed);
            replace_strings_recursive(&mut p.1, old_id, new_id, changed);
        }
        TtValue::Array(items) => {
            for item in items {
                replace_strings_recursive(item, old_id, new_id, changed);
            }
        }
        TtValue::Object(fields) => {
            for (_, v) in fields {
                replace_strings_recursive(v, old_id, new_id, changed);
            }
        }
        _ => {}
    }
}

fn capture_preserved_avatar_strings(
    sf: &SerializedAssetFile,
    old_id: &str,
    excluded: &HashSet<i64>,
) -> Vec<String> {
    fn walk(val: &TtValue, path: &str, old_id: &str, out: &mut Vec<String>) {
        match val {
            TtValue::Str(raw) => {
                let s = String::from_utf8_lossy(raw);
                if contains_ignore_case(&s, old_id) {
                    out.push(format!("{path}={s}"));
                }
            }
            TtValue::Pair(p) => {
                walk(&p.0, &format!("{path}.first"), old_id, out);
                walk(&p.1, &format!("{path}.second"), old_id, out);
            }
            TtValue::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    walk(item, &format!("{path}[{i}]"), old_id, out);
                }
            }
            TtValue::Object(fields) => {
                for (k, v) in fields {
                    walk(v, &format!("{path}.{k}"), old_id, out);
                }
            }
            _ => {}
        }
    }

    let mut out = Vec::new();
    for &pid in &sf.object_order {
        if excluded.contains(&pid) {
            continue;
        }
        let info = &sf.objects[&pid];
        if let Ok(val) = sf.read_object(info) {
            walk(&val, &format!("{}:{}", info.class_id, pid), old_id, &mut out);
        }
    }
    out.sort();
    out
}

pub fn hotswap_avatar(
    in_path: &Path,
    out_path: &Path,
    new_avatar_id: &str,
    cancelled: Option<&AtomicBool>,
    on_log: &(dyn Fn(&str) + Sync),
    on_progress: Option<&(dyn Fn(u8) + Sync)>,
) -> Result<HotswapOutcome, String> {
    if !is_standard_avatar_id(new_avatar_id) {
        return Err(format!("目标 Avatar ID 非法: {new_avatar_id}"));
    }
    let source_size = fs::metadata(in_path)
        .map_err(|e| format!("无法读取源包大小: {e}"))?
        .len();
    let source_sha256 = sha256_file(in_path)?;
    let bundle = UnityFsBundle::inspect(in_path)?;
    let source_comp = bundle.primary_compression();
    let block_dir_at_end = bundle.block_dir_at_end();
    let source_dir_count = bundle.nodes.len();

    let target_ver = normalize_avatar_unity_version(&bundle.version_engine);
    let override_ver = if !target_ver.eq_ignore_ascii_case(&bundle.version_engine) {
        on_log(&format!(
            "[HOTSWAP] Avatar 兼容 UnityVersion: {} -> {}",
            bundle.version_engine, target_ver
        ));
        Some(target_ver.as_str())
    } else {
        None
    };

    let uid = uuid::Uuid::new_v4().simple().to_string();
    let tmp_payload = out_path.with_extension(format!("payload-{uid}.tmp"));
    let tmp_raw = out_path.with_extension(format!("raw-{uid}.tmp"));

    let work = (|| -> Result<HotswapOutcome, String> {
        on_log(&format!(
            "[HOTSWAP] 解压源包 ({}, blocks={}, dirs={})...",
            source_comp.name(),
            bundle.blocks.len(),
            bundle.nodes.len()
        ));
        bundle.unpack_payload_to_file(
            in_path,
            &tmp_payload,
            cancelled,
            Some(&|done, total| {
                if let Some(cb) = on_progress {
                    let pct = if total > 0 { ((done * 25) / total).min(25) as u8 } else { 15 };
                    cb(pct);
                }
            }),
        )?;
        if let Some(flag) = cancelled {
            if flag.load(Ordering::Relaxed) {
                return Err("操作已取消".to_string());
            }
        }

        let node0 = bundle.nodes.first().ok_or("Bundle 缺少主资产节点")?;
        let raw0 = UnityFsBundle::read_node_from_payload(&tmp_payload, node0)?;
        let sf = SerializedAssetFile::parse(node0.index, node0.name.clone(), raw0)?;
        let target_platform = sf.target_platform;

        let selection = find_authoritative_avatar_pipeline(&sf)?;
        let old_id = selection.pipeline.blueprint_id.clone();
        on_log(&format!(
            "[HOTSWAP] 权威 PipelineManager path={} go='{}' {} -> {}",
            selection.pipeline.path_id, selection.pipeline.game_object_name, old_id, new_avatar_id
        ));
        on_log(&format!(
            "[HOTSWAP] 关联 AssetBundle path={} name='{}'",
            selection.asset_bundle.path_id, selection.asset_bundle.name
        ));

        let mut modified_ids = HashSet::new();
        modified_ids.insert(selection.pipeline.path_id);
        modified_ids.insert(selection.pipeline.game_object_path_id);
        modified_ids.insert(selection.asset_bundle.path_id);

        let preserved_before = capture_preserved_avatar_strings(&sf, &old_id, &modified_ids);
        on_log(&format!(
            "[HOTSWAP] 保留非上传元数据内部引用数={}",
            preserved_before.len()
        ));

        let mut replacements: HashMap<i64, Vec<u8>> = HashMap::new();

        // 1. Patch PipelineManager.blueprintId
        let pm_info = sf
            .objects
            .get(&selection.pipeline.path_id)
            .ok_or("找不到 PipelineManager 对象")?;
        let mut pm_val = sf.read_object(pm_info)?;
        set_string_field(&mut pm_val, "blueprintId", new_avatar_id)?;
        replacements.insert(pm_info.path_id, sf.serialize_object(pm_info, &pm_val)?);

        // 2. Patch AssetBundle metadata strings
        let ab_info = sf
            .objects
            .get(&selection.asset_bundle.path_id)
            .ok_or("找不到 AssetBundle 对象")?;
        let mut ab_val = sf.read_object(ab_info)?;
        let mut ab_changes = 0usize;
        replace_strings_recursive(&mut ab_val, &old_id, new_avatar_id, &mut ab_changes);
        if ab_changes < 2 {
            return Err(format!(
                "AssetBundle 元数据字段修改数不足 (changed={ab_changes}, 预期>=2)"
            ));
        }
        let new_bundle_name = ab_val
            .get("m_AssetBundleName")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| ab_val.get("m_Name").and_then(|v| v.as_str()))
            .unwrap_or_default();
        replacements.insert(ab_info.path_id, sf.serialize_object(ab_info, &ab_val)?);

        // 3. Patch root GameObject.m_Name
        let go_info = sf
            .objects
            .get(&selection.pipeline.game_object_path_id)
            .ok_or("找不到 Avatar 根 GameObject")?;
        let mut go_val = sf.read_object(go_info)?;
        let cur_go_name = go_val
            .get("m_Name")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let expected_root_name = if contains_ignore_case(&cur_go_name, &old_id) {
            replace_ordinal_ignore_case(&cur_go_name, &old_id, new_avatar_id).0
        } else {
            derive_root_prefab_name(&selection.asset_bundle.name, &old_id, new_avatar_id)?
        };
        set_string_field(&mut go_val, "m_Name", &expected_root_name)?;
        replacements.insert(go_info.path_id, sf.serialize_object(go_info, &go_val)?);

        if let Some(cb) = on_progress {
            cb(35);
        }

        // Rebuild dir[0] SerializedFile bytes
        let sf_ver_override = override_ver.or_else(|| {
            if !sf.unity_version.eq_ignore_ascii_case(&target_ver)
                && sf.unity_version.to_ascii_lowercase().starts_with("2022.3.22f2")
            {
                Some(target_ver.as_str())
            } else {
                None
            }
        });
        let rebuilt_node0 = sf.rebuild_bytes(&replacements, sf_ver_override, None)?;
        let mut replaced_nodes = HashMap::new();
        replaced_nodes.insert(node0.index, rebuilt_node0);

        // Write raw uncompressed UnityFS bundle
        let (_new_nodes, _raw_data_off, raw_payload_len) = bundle.write_uncompressed_bundle(
            &tmp_payload,
            &replaced_nodes,
            override_ver,
            None,
            &tmp_raw,
        )?;
        on_log(&format!("[HOTSWAP] 已写入 raw bundle (payload={} B)", raw_payload_len));

        // Rewrite CAB names in raw bundle using exact new_bundle_name -> CAB-MD4(lower(bundleName))
        let cab_override = std::env::var("HOTUPLOAD_CAB_OVERRIDE").ok();
        let randomize_cab = matches!(
            std::env::var("HOTUPLOAD_RANDOMIZE_CAB").ok().as_deref(),
            Some("1") | Some("true") | Some("TRUE")
        );
        let cab_outcome = cab_patch::rewrite_cab_names_in_file(
            &tmp_raw,
            if new_bundle_name.is_empty() { None } else { Some(&new_bundle_name) },
            cab_override.as_deref(),
            randomize_cab,
            Some(new_avatar_id),
        )?;
        on_log(&format!("[HOTSWAP] CAB 改写: {}", cab_outcome.summary));

        // Structured post-patch verification on raw bundle
        verify_avatar_raw_bundle(
            &tmp_raw,
            &old_id,
            new_avatar_id,
            &expected_root_name,
            &modified_ids,
            &preserved_before,
        )?;
        on_log("[HOTSWAP] 结构化回读复核通过（PipelineManager / AssetBundle / 根名称 / 内部保留引用一致）。");
        if let Some(cb) = on_progress {
            cb(45);
        }

        // Always pack Avatar with locked canonical single-stream native LZMA!
        on_log(&format!(
            "[FAST] 标准单流原生 LZMA 重打包 (dict=2MiB, fb=32, blockDirAtEnd={})...",
            block_dir_at_end
        ));
        let out_size = UnityFsBundle::pack_raw_bundle(
            &tmp_raw,
            out_path,
            BundleCompression::Lzma,
            block_dir_at_end,
            cancelled,
            Some(&|done, total| {
                if let Some(cb) = on_progress {
                    let pct = if total > 0 { 45 + ((done * 50) / total).min(50) as u8 } else { 70 };
                    cb(pct);
                }
            }),
        )?;

        let output_sha256 = sha256_file(out_path)?;
        let out_bundle = UnityFsBundle::inspect(out_path)?;
        if let Some(cb) = on_progress {
            cb(100);
        }

        Ok(HotswapOutcome {
            diff: UnityFsDiffSummary {
                source_size,
                output_size: out_size,
                source_sha256,
                output_sha256,
                source_compression: source_comp.name().to_string(),
                output_compression: out_bundle.primary_compression().name().to_string(),
                source_block_dir_at_end: block_dir_at_end,
                output_block_dir_at_end: out_bundle.block_dir_at_end(),
                source_dir_count,
                output_dir_count: out_bundle.nodes.len(),
                old_blueprint_id: old_id.clone(),
                new_blueprint_id: new_avatar_id.to_string(),
                cab_summary: cab_outcome.summary,
                unity_version: out_bundle.version_engine.clone(),
                target_platform,
            },
            unity_version: out_bundle.version_engine,
            target_platform,
            old_blueprint_id: old_id,
            new_blueprint_id: new_avatar_id.to_string(),
        })
    })();

    let _ = fs::remove_file(&tmp_payload);
    let _ = fs::remove_file(&tmp_raw);
    work
}

fn verify_avatar_raw_bundle(
    raw_path: &Path,
    old_id: &str,
    expected_new_id: &str,
    expected_root_name: &str,
    modified_ids: &HashSet<i64>,
    expected_preserved: &[String],
) -> Result<(), String> {
    let raw_bun = UnityFsBundle::inspect(raw_path)?;
    let node0 = raw_bun.nodes.first().ok_or("raw bundle 缺少主节点")?;
    let mut f = fs::File::open(raw_path).map_err(|e| e.to_string())?;
    use std::io::{Read, Seek, SeekFrom};
    f.seek(SeekFrom::Start(raw_bun.data_start + node0.offset))
        .map_err(|e| e.to_string())?;
    let mut node0_bytes = vec![0u8; node0.size as usize];
    f.read_exact(&mut node0_bytes).map_err(|e| e.to_string())?;
    let sf = SerializedAssetFile::parse(node0.index, node0.name.clone(), node0_bytes)?;
    let sel = find_authoritative_avatar_pipeline(&sf)?;
    if !sel.pipeline.blueprint_id.eq_ignore_ascii_case(expected_new_id) {
        return Err("回读复核失败：PipelineManager blueprintId 未更新".to_string());
    }
    if !contains_ignore_case(&sel.asset_bundle.name, expected_new_id) {
        return Err("回读复核失败：AssetBundle 名称未包含新 Avatar ID".to_string());
    }
    if sel.pipeline.game_object_name != expected_root_name {
        return Err(format!(
            "回读复核失败：根 GameObject 名称不一致 ('{}' != '{}')",
            sel.pipeline.game_object_name, expected_root_name
        ));
    }
    let actual_preserved = capture_preserved_avatar_strings(&sf, old_id, modified_ids);
    if actual_preserved != expected_preserved {
        return Err("回读复核失败：非目标上传元数据的内部字符串引用发生了意外变化".to_string());
    }
    Ok(())
}

pub fn probe_world(path: &Path, cancelled: Option<&AtomicBool>) -> Result<WorldProbeInfo, String> {
    let bundle = UnityFsBundle::inspect(path)?;
    let uid = uuid::Uuid::new_v4().simple().to_string();
    let tmp_payload = std::env::temp_dir().join(format!("mc_wprobe_{uid}.payload"));
    let res = (|| -> Result<WorldProbeInfo, String> {
        bundle.unpack_payload_to_file(path, &tmp_payload, cancelled, None)?;
        let mut found_world_id = String::new();
        let mut scene_name = String::new();
        let mut unity_ver = bundle.version_engine.clone();
        let mut platform: i32 = 0;

        for node in &bundle.nodes {
            if is_resource_entry(&node.name) {
                continue;
            }
            let Ok(bytes) = UnityFsBundle::read_node_from_payload(&tmp_payload, node) else {
                continue;
            };
            let Ok(sf) = SerializedAssetFile::parse(node.index, node.name.clone(), bytes) else {
                continue;
            };
            if platform == 0 {
                platform = sf.target_platform;
            }
            if unity_ver.is_empty() && !sf.unity_version.is_empty() {
                unity_ver = sf.unity_version.clone();
            }
            for info in sf.assets_of_class(114) {
                let Ok(val) = sf.read_object_filtered(info, &["blueprintId"]) else {
                    continue;
                };
                let Some(bp) = val.get("blueprintId").and_then(|v| v.as_str()) else {
                    continue;
                };
                if !is_standard_world_id(&bp) {
                    continue;
                }
                if !found_world_id.is_empty() && !found_world_id.eq_ignore_ascii_case(&bp) {
                    return Err("探测到多个不同的世界 World ID".to_string());
                }
                found_world_id = bp;
                scene_name = node.name.clone();
            }
        }
        if found_world_id.is_empty() {
            return Err("未在世界包中找到包含 wrld_ blueprintId 的 PipelineManager".to_string());
        }
        let has_sig = world_sign::extract_world_signature(path)
            .ok()
            .flatten()
            .is_some();
        let platform_name = match platform {
            19 => "PC (Windows)".to_string(),
            13 => "Quest (Android)".to_string(),
            9 => "iOS".to_string(),
            other => format!("Platform({other})"),
        };
        Ok(WorldProbeInfo {
            path: path.display().to_string(),
            platform,
            platform_name,
            world_id: found_world_id,
            unity_version: unity_ver,
            scene_name,
            has_embedded_signature: has_sig,
        })
    })();
    let _ = fs::remove_file(&tmp_payload);
    res
}

pub fn hotswap_world(
    in_path: &Path,
    out_path: &Path,
    new_world_id: &str,
    expected_target_platform: Option<i32>,
    requested_compression: Option<BundleCompression>,
    cancelled: Option<&AtomicBool>,
    on_log: &(dyn Fn(&str) + Sync),
    on_progress: Option<&(dyn Fn(u8) + Sync)>,
) -> Result<HotswapOutcome, String> {
    if !is_standard_world_id(new_world_id) {
        return Err(format!("目标 World ID 非法: {new_world_id}"));
    }
    let source_size = fs::metadata(in_path)
        .map_err(|e| format!("无法读取源世界包大小: {e}"))?
        .len();
    let source_sha256 = sha256_file(in_path)?;
    let bundle = UnityFsBundle::inspect(in_path)?;
    let source_comp = bundle.primary_compression();
    let out_comp = requested_compression.unwrap_or(source_comp);
    let block_dir_at_end = bundle.block_dir_at_end();
    let source_dir_count = bundle.nodes.len();

    let uid = uuid::Uuid::new_v4().simple().to_string();
    let tmp_payload = out_path.with_extension(format!("wpayload-{uid}.tmp"));
    let tmp_raw = out_path.with_extension(format!("wraw-{uid}.tmp"));

    let work = (|| -> Result<HotswapOutcome, String> {
        on_log(&format!(
            "[HOTSWAP] 解压世界包 ({}, blocks={}, dirs={})...",
            source_comp.name(),
            bundle.blocks.len(),
            bundle.nodes.len()
        ));
        bundle.unpack_payload_to_file(
            in_path,
            &tmp_payload,
            cancelled,
            Some(&|done, total| {
                if let Some(cb) = on_progress {
                    let pct = if total > 0 { ((done * 30) / total).min(30) as u8 } else { 15 };
                    cb(pct);
                }
            }),
        )?;

        let mut target_node_idx: Option<usize> = None;
        let mut target_sf: Option<SerializedAssetFile> = None;
        let mut target_pm_pid: Option<i64> = None;
        let mut old_id = String::new();

        for node in &bundle.nodes {
            if is_resource_entry(&node.name) {
                continue;
            }
            let Ok(bytes) = UnityFsBundle::read_node_from_payload(&tmp_payload, node) else {
                continue;
            };
            let Ok(sf) = SerializedAssetFile::parse(node.index, node.name.clone(), bytes) else {
                continue;
            };
            for info in sf.assets_of_class(114) {
                let Ok(val) = sf.read_object_filtered(info, &["blueprintId"]) else {
                    continue;
                };
                let Some(bp) = val.get("blueprintId").and_then(|v| v.as_str()) else {
                    continue;
                };
                if !is_standard_world_id(&bp) {
                    continue;
                }
                if target_pm_pid.is_some() && !old_id.eq_ignore_ascii_case(&bp) {
                    return Err("发现多个不同的世界 PipelineManager blueprintId，拒绝模糊改写".to_string());
                }
                target_node_idx = Some(node.index);
                target_pm_pid = Some(info.path_id);
                old_id = bp;
            }
            if target_pm_pid.is_some() {
                on_log(&format!(
                    "[HOTSWAP] 定位世界 PipelineManager 于目录 #{} ({}), old_id={}",
                    node.index, node.name, old_id
                ));
                target_sf = Some(sf);
                break;
            }
        }

        let (node_idx, sf, pm_pid) = match (target_node_idx, target_sf, target_pm_pid) {
            (Some(i), Some(s), Some(p)) => (i, s, p),
            _ => return Err("世界包内未找到 wrld_ PipelineManager".to_string()),
        };

        let detected_plat = sf.target_platform;
        if let Some(exp_plat) = expected_target_platform {
            if detected_plat != exp_plat {
                return Err(format!(
                    "世界包平台不匹配：期望 TargetPlatform={exp_plat}，实际={detected_plat}"
                ));
            }
        }

        let pm_info = sf.objects.get(&pm_pid).ok_or("找不到世界 PipelineManager")?;
        let mut pm_val = sf.read_object(pm_info)?;
        set_string_field(&mut pm_val, "blueprintId", new_world_id)?;
        let mut replacements = HashMap::new();
        replacements.insert(pm_pid, sf.serialize_object(pm_info, &pm_val)?);

        let rebuilt_sf = sf.rebuild_bytes(&replacements, None, None)?;
        let mut replaced_nodes = HashMap::new();
        replaced_nodes.insert(node_idx, rebuilt_sf);

        bundle.write_uncompressed_bundle(&tmp_payload, &replaced_nodes, None, None, &tmp_raw)?;

        let cab_summary = "world CAB unchanged (scene bundle name preserved)".to_string();
        verify_world_raw_bundle(&tmp_raw, node_idx, new_world_id)?;
        on_log(&format!("[HOTSWAP] 世界回读校验通过：worldId={new_world_id}, platform={detected_plat}"));
        if let Some(cb) = on_progress {
            cb(45);
        }

        on_log(&format!(
            "[FAST] 重打包世界 ({}, blockDirAtEnd={})...",
            out_comp.name(),
            block_dir_at_end
        ));
        let out_size = UnityFsBundle::pack_raw_bundle(
            &tmp_raw,
            out_path,
            out_comp,
            block_dir_at_end,
            cancelled,
            Some(&|done, total| {
                if let Some(cb) = on_progress {
                    let pct = if total > 0 { 45 + ((done * 50) / total).min(50) as u8 } else { 70 };
                    cb(pct);
                }
            }),
        )?;

        let output_sha256 = sha256_file(out_path)?;
        let out_bundle = UnityFsBundle::inspect(out_path)?;
        if let Some(cb) = on_progress {
            cb(100);
        }

        Ok(HotswapOutcome {
            diff: UnityFsDiffSummary {
                source_size,
                output_size: out_size,
                source_sha256,
                output_sha256,
                source_compression: source_comp.name().to_string(),
                output_compression: out_bundle.primary_compression().name().to_string(),
                source_block_dir_at_end: block_dir_at_end,
                output_block_dir_at_end: out_bundle.block_dir_at_end(),
                source_dir_count,
                output_dir_count: out_bundle.nodes.len(),
                old_blueprint_id: old_id.clone(),
                new_blueprint_id: new_world_id.to_string(),
                cab_summary,
                unity_version: out_bundle.version_engine.clone(),
                target_platform: detected_plat,
            },
            unity_version: out_bundle.version_engine,
            target_platform: detected_plat,
            old_blueprint_id: old_id,
            new_blueprint_id: new_world_id.to_string(),
        })
    })();

    let _ = fs::remove_file(&tmp_payload);
    let _ = fs::remove_file(&tmp_raw);
    work
}

fn verify_world_raw_bundle(raw_path: &Path, node_idx: usize, expected_world_id: &str) -> Result<(), String> {
    let raw_bun = UnityFsBundle::inspect(raw_path)?;
    let node = raw_bun
        .nodes
        .get(node_idx)
        .ok_or("raw 世界包目录索引越界")?;
    let mut f = fs::File::open(raw_path).map_err(|e| e.to_string())?;
    use std::io::{Read, Seek, SeekFrom};
    f.seek(SeekFrom::Start(raw_bun.data_start + node.offset))
        .map_err(|e| e.to_string())?;
    let mut bytes = vec![0u8; node.size as usize];
    f.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let sf = SerializedAssetFile::parse(node.index, node.name.clone(), bytes)?;
    let mut matched = false;
    for info in sf.assets_of_class(114) {
        if let Ok(val) = sf.read_object_filtered(info, &["blueprintId"]) {
            if let Some(bp) = val.get("blueprintId").and_then(|v| v.as_str()) {
                if is_standard_world_id(&bp) {
                    if !bp.eq_ignore_ascii_case(expected_world_id) {
                        return Err(format!("世界回读复核失败：残留旧 ID {bp}"));
                    }
                    matched = true;
                }
            }
        }
    }
    if !matched {
        return Err("世界回读复核失败：未找到新的 World ID".to_string());
    }
    Ok(())
}
