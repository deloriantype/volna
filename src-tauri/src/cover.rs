use crate::models::DominantColors;
use anyhow::Result;
use image::imageops::FilterType;
use std::path::PathBuf;

pub async fn extract_dominant_colors(
    client: &reqwest::Client,
    cover_url: &str,
) -> DominantColors {
    let Ok(resp) = client.get(cover_url).send().await else {
        return DominantColors::default();
    };
    let Ok(bytes) = resp.bytes().await else {
        return DominantColors::default();
    };
    let Ok(img) = image::load_from_memory(&bytes) else {
        return DominantColors::default();
    };

    let small = img.resize_exact(24, 24, FilterType::Triangle).to_rgb8();
    let mut buckets: Vec<(f32, [u8; 3])> = Vec::new();

    for pixel in small.pixels() {
        let r = pixel[0] as f32;
        let g = pixel[1] as f32;
        let b = pixel[2] as f32;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let lum = (max + min) / 510.0;
        let sat = if max > 0.0 { (max - min) / max } else { 0.0 };

        // Prefer vibrant colors that aren't near-black or blown-out white
        if lum > 0.12 && lum < 0.88 {
            let score = sat * 2.5 + (0.5 - (lum - 0.5).abs());
            buckets.push((score, [pixel[0], pixel[1], pixel[2]]));
        }
    }

    if buckets.is_empty() {
        return DominantColors::default();
    }

    buckets.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let a = buckets[0].1;
    let b = pick_distinct(&buckets, &[a]).unwrap_or([
        a[0].saturating_add(40),
        a[1].saturating_add(20),
        a[2].saturating_add(60),
    ]);
    let c = pick_distinct(&buckets, &[a, b]).unwrap_or([
        b[2],
        a[0],
        b[1],
    ]);

    DominantColors { a, b, c }
}

fn pick_distinct(buckets: &[(f32, [u8; 3])], existing: &[[u8; 3]]) -> Option<[u8; 3]> {
    for &(_, col) in buckets {
        let far_enough = existing.iter().all(|e| {
            let dr = col[0] as i32 - e[0] as i32;
            let dg = col[1] as i32 - e[1] as i32;
            let db = col[2] as i32 - e[2] as i32;
            dr * dr + dg * dg + db * db > 4500
        });
        if far_enough {
            return Some(col);
        }
    }
    None
}

pub async fn download_cover_to_downloads(
    client: &reqwest::Client,
    cover_url: &str,
    file_stem: &str,
) -> Result<String> {
    let high_res = cover_url
        .replace("/100x100", "/1000x1000")
        .replace("/200x200", "/1000x1000")
        .replace("/400x400", "/1000x1000")
        .replace("-large.", "-t500x500.");

    let resp = client.get(&high_res).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow::anyhow!("Не удалось скачать обложку: HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await?;
    let downloads_dir = dirs::download_dir().unwrap_or_else(|| PathBuf::from("."));
    let safe_name: String = file_stem
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let target = downloads_dir.join(format!("{safe_name}_cover.jpg"));
    std::fs::write(&target, &bytes)?;
    Ok(target.to_string_lossy().to_string())
}
