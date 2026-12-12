use std::fs;
use std::io::{BufWriter, Read};
use std::path::{Path, PathBuf};

pub const MAX_COVER_BYTES: u64 = 3 * 1024 * 1024;

pub fn ensure_default_cover(runtime_dir: &Path) -> Result<PathBuf, String> {
    let assets_dir = runtime_dir.join("assets");
    fs::create_dir_all(&assets_dir).map_err(|e| format!("创建默认封面目录失败: {e}"))?;
    let path = assets_dir.join("mianchuan-cover-v2.png");
    if path.exists() && fs::metadata(&path).map(|m| m.len() > 256).unwrap_or(false) {
        return Ok(path);
    }
    write_neutral_landscape_png(&path)?;
    Ok(path)
}

pub fn write_neutral_landscape_png(path: &Path) -> Result<(), String> {
    let w: u32 = 512;
    let h: u32 = 384;
    let mut rgb = vec![0u8; (w * h * 3) as usize];

    for y in 0..h {
        let fy = y as f32 / (h - 1) as f32;
        for x in 0..w {
            let fx = x as f32 / (w - 1) as f32;
            let mut r = 24.0 + 38.0 * fy + 18.0 * (1.0 - (fx - 0.72).abs() * 1.4).max(0.0);
            let mut g = 34.0 + 52.0 * fy + 16.0 * (1.0 - (fx - 0.72).abs() * 1.4).max(0.0);
            let mut b = 56.0 + 70.0 * fy;

            let dx = (fx - 0.74) * (w as f32 / h as f32);
            let dy = fy - 0.28;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 0.085 {
                r = 228.0;
                g = 236.0;
                b = 244.0;
            } else if dist < 0.24 {
                let glow = ((0.24 - dist) / 0.155).powi(2) * 0.45;
                r += glow * 110.0;
                g += glow * 130.0;
                b += glow * 140.0;
            }

            let far_y = 0.56 - 0.09 * (fx * 5.2 + 0.4).sin() - 0.05 * (fx * 11.0).cos();
            if fy > far_y {
                let t = ((fy - far_y) * 2.5).clamp(0.0, 1.0);
                r = 30.0 * (1.0 - t) + 20.0 * t;
                g = 48.0 * (1.0 - t) + 34.0 * t;
                b = 70.0 * (1.0 - t) + 54.0 * t;
            }

            let mid_y = 0.67 - 0.07 * (fx * 4.4 + 2.1).sin() - 0.03 * (fx * 9.3).sin();
            if fy > mid_y {
                let t = ((fy - mid_y) * 3.0).clamp(0.0, 1.0);
                r = 18.0 * (1.0 - t) + 12.0 * t;
                g = 36.0 * (1.0 - t) + 24.0 * t;
                b = 54.0 * (1.0 - t) + 40.0 * t;
            }

            if fy > 0.78 {
                let wave = ((fx * 34.0 + fy * 80.0).sin() * 4.0)
                    * (1.0 - (fx - 0.74).abs()).max(0.0);
                r = 14.0 + wave.max(0.0) * 3.5;
                g = 24.0 + wave.max(0.0) * 4.0;
                b = 38.0 + wave.max(0.0) * 4.5;
            }

            let idx = ((y * w + x) * 3) as usize;
            rgb[idx] = r.clamp(0.0, 255.0) as u8;
            rgb[idx + 1] = g.clamp(0.0, 255.0) as u8;
            rgb[idx + 2] = b.clamp(0.0, 255.0) as u8;
        }
    }

    let file = fs::File::create(path).map_err(|e| format!("创建默认封面失败: {e}"))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("写入 PNG 头失败: {e}"))?;
    writer
        .write_image_data(&rgb)
        .map_err(|e| format!("写入 PNG 数据失败: {e}"))?;
    Ok(())
}

pub fn validate_cover_image(path: &Path) -> Result<(String, u64), String> {
    let meta = fs::metadata(path).map_err(|e| format!("无法读取封面文件: {e}"))?;
    if meta.len() < 16 {
        return Err("封面文件过小，不是有效图片。".to_string());
    }
    if meta.len() > MAX_COVER_BYTES {
        return Err(format!(
            "封面图片超过 3 MiB 限制（当前 {:.2} MiB），请压缩后重试。",
            meta.len() as f64 / (1024.0 * 1024.0)
        ));
    }
    let mut f = fs::File::open(path).map_err(|e| format!("无法打开封面文件: {e}"))?;
    let mut head = [0u8; 16];
    let n = f
        .read(&mut head)
        .map_err(|e| format!("读取封面文件头失败: {e}"))?;
    if n < 12 {
        return Err("封面文件头不完整。".to_string());
    }
    let detected = if &head[..8] == b"\x89PNG\r\n\x1a\n" {
        "image/png"
    } else if head[0] == 0xFF && head[1] == 0xD8 && head[2] == 0xFF {
        "image/jpeg"
    } else if &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        "image/webp"
    } else {
        return Err("封面图片格式不受支持（仅支持 PNG / JPG / WebP，且文件头必须匹配）。".to_string());
    };
    Ok((detected.to_string(), meta.len()))
}
