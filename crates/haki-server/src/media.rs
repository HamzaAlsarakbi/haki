use std::path::{Path, PathBuf};

use regex::Regex;
use sha2::{Digest, Sha256};
use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct PreparedChunk {
    pub chunk_id: String,
    pub chunk_index: u32,
    pub total_chunks: u32,
    pub offset_ms: u64,
    pub duration_ms: u64,
    pub audio_path: PathBuf,
    pub audio_sha256: String,
}

#[derive(Debug, Clone)]
pub struct PreparedMedia {
    pub duration_ms: u64,
    pub chunks: Vec<PreparedChunk>,
}

/// Extracts 48 kbps 16 kHz mono MP3 directly from a Plex HTTP media URL (passing `X-Plex-Token`
/// via `-headers` so the token never appears in URLs or logs), then slices on natural silences.
pub async fn prepare_plex_audio(
    work_dir: &Path,
    media_url: &str,
    plex_token: &str,
) -> Result<PreparedMedia, String> {
    tokio::fs::create_dir_all(work_dir)
        .await
        .map_err(|e| format!("mkdir failed: {e}"))?;
    let full_mp3 = work_dir.join("full.mp3");
    let header_arg = format!("X-Plex-Token: {plex_token}\r\n");

    let out = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-reconnect",
            "1",
            "-reconnect_streamed",
            "1",
            "-reconnect_delay_max",
            "5",
            "-rw_timeout",
            "30000000",
            "-headers",
            &header_arg,
            "-i",
            media_url,
            "-vn",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-c:a",
            "libmp3lame",
            "-b:a",
            "48k",
        ])
        .arg(&full_mp3)
        .output()
        .await
        .map_err(|e| format!("ffmpeg spawn failed: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let detail: String = stderr.trim().chars().take(240).collect();
        return Err(if detail.is_empty() {
            format!("ffmpeg extract failed with status {}", out.status)
        } else {
            format!("ffmpeg extract failed ({}): {detail}", out.status)
        });
    }
    slice_audio_on_silences(work_dir, &full_mp3).await
}

/// Downloads audio from a YouTube URL via `yt-dlp` -> 48 kbps mono MP3, then slices on silences.
pub async fn prepare_youtube_audio(work_dir: &Path, url: &str) -> Result<PreparedMedia, String> {
    tokio::fs::create_dir_all(work_dir)
        .await
        .map_err(|e| format!("mkdir failed: {e}"))?;
    let template = work_dir.join("source.%(ext)s");
    let out = Command::new("yt-dlp")
        .args([
            "--no-playlist",
            "-x",
            "--audio-format",
            "mp3",
            "--audio-quality",
            "48K",
            "--postprocessor-args",
            "ffmpeg:-ac 1 -ar 16000 -b:a 48k",
            "-o",
        ])
        .arg(&template)
        .arg(url)
        .output()
        .await
        .map_err(|e| format!("yt-dlp spawn failed: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("yt-dlp failed: {}", stderr.chars().take(240).collect::<String>()));
    }
    let full_mp3 = work_dir.join("source.mp3");
    if !full_mp3.exists() {
        return Err("yt-dlp did not produce source.mp3".to_string());
    }
    slice_audio_on_silences(work_dir, &full_mp3).await
}

async fn probe_duration_s(mp3_path: &Path) -> Result<f64, String> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(mp3_path)
        .output()
        .await
        .map_err(|e| format!("ffprobe failed: {e}"))?;
    if !out.status.success() {
        return Err("ffprobe returned non-zero status".into());
    }
    let s = String::from_utf8_lossy(&out.stdout);
    s.trim()
        .parse::<f64>()
        .map_err(|e| format!("ffprobe duration parse error: {e}"))
}

async fn detect_silences(mp3_path: &Path) -> Result<Vec<(f64, f64)>, String> {
    let out = Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-i"])
        .arg(mp3_path)
        .args(["-af", "silencedetect=n=-32dB:d=0.6", "-f", "null", "-"])
        .output()
        .await
        .map_err(|e| format!("ffmpeg silencedetect failed: {e}"))?;

    let stderr = String::from_utf8_lossy(&out.stderr);
    let re_start = Regex::new(r"silence_start:\s*([0-9.]+)").expect("regex");
    let re_end = Regex::new(r"silence_end:\s*([0-9.]+)\s*\|\s*silence_duration:\s*([0-9.]+)")
        .expect("regex");

    let mut silences = Vec::new();
    let mut cur_start: Option<f64> = None;
    for line in stderr.lines() {
        if let Some(c) = re_start.captures(line) {
            cur_start = c[1].parse().ok();
        } else if let Some(c) = re_end.captures(line) {
            let end: f64 = c[1].parse().unwrap_or(0.0);
            let sdur: f64 = c[2].parse().unwrap_or(0.0);
            let start = cur_start.unwrap_or_else(|| (end - sdur).max(0.0));
            let mid = (start + end) / 2.0;
            silences.push((mid, sdur));
            cur_start = None;
        }
    }
    Ok(silences)
}

pub fn compute_silence_cuts(duration_s: f64, silences: &[(f64, f64)]) -> Vec<f64> {
    let mut cuts = vec![0.0];
    let mut t = 0.0;
    while duration_s - t > 310.0 {
        let lo = t + 200.0;
        let hi = t + 295.0;
        let target = t + 255.0;
        let best = silences
            .iter()
            .filter(|(mid, _)| *mid >= lo && *mid <= hi)
            .max_by(|(m1, d1), (m2, d2)| {
                let s1 = *d1 - (*m1 - target).abs() * 0.01;
                let s2 = *d2 - (*m2 - target).abs() * 0.01;
                s1.partial_cmp(&s2).unwrap_or(std::cmp::Ordering::Equal)
            });
        let cut = match best {
            Some((mid, _)) => (*mid * 1000.0).round() / 1000.0,
            None => ((target) * 1000.0).round() / 1000.0,
        };
        cuts.push(cut);
        t = cut;
    }
    cuts.push((duration_s * 1000.0).round() / 1000.0);
    cuts
}

pub async fn slice_audio_on_silences(work_dir: &Path, full_mp3: &Path) -> Result<PreparedMedia, String> {
    let duration_s = probe_duration_s(full_mp3).await?;
    let silences = detect_silences(full_mp3).await?;
    let cuts = compute_silence_cuts(duration_s, &silences);
    let total = (cuts.len().saturating_sub(1)) as u32;
    let chunks_dir = work_dir.join("chunks");
    tokio::fs::create_dir_all(&chunks_dir)
        .await
        .map_err(|e| format!("mkdir chunks failed: {e}"))?;

    let mut chunks = Vec::with_capacity(total as usize);
    for idx in 0..(total as usize) {
        let start = cuts[idx];
        let end = cuts[idx + 1];
        let cid = format!("chk_{}", uuid::Uuid::new_v4().simple());
        let out_mp3 = chunks_dir.join(format!("chunk_{:02}.mp3", idx + 1));

        let status = Command::new("ffmpeg")
            .args([
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-ss",
                &format!("{start:.3}"),
                "-to",
                &format!("{end:.3}"),
                "-i",
            ])
            .arg(full_mp3)
            .args(["-c", "copy"])
            .arg(&out_mp3)
            .status()
            .await
            .map_err(|e| format!("ffmpeg slice failed: {e}"))?;

        if !status.success() {
            return Err(format!("ffmpeg slice chunk {} failed", idx + 1));
        }
        let bytes = tokio::fs::read(&out_mp3)
            .await
            .map_err(|e| format!("read chunk failed: {e}"))?;
        let sha = hex::encode(Sha256::digest(&bytes));
        chunks.push(PreparedChunk {
            chunk_id: cid,
            chunk_index: (idx + 1) as u32,
            total_chunks: total,
            offset_ms: (start * 1000.0).round() as u64,
            duration_ms: ((end - start).max(0.1) * 1000.0).round() as u64,
            audio_path: out_mp3,
            audio_sha256: sha,
        });
    }

    Ok(PreparedMedia {
        duration_ms: (duration_s * 1000.0).round() as u64,
        chunks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_cuts_pick_longest_gap_in_window() {
        let silences = vec![(120.0, 2.0), (242.5, 3.4), (260.0, 0.8), (505.0, 2.5)];
        let cuts = compute_silence_cuts(620.0, &silences);
        assert_eq!(cuts.len(), 4);
        assert!((cuts[1] - 242.5).abs() < 0.01);
        assert!((cuts[2] - 505.0).abs() < 0.01);
        assert!((cuts[3] - 620.0).abs() < 0.01);
    }
}
