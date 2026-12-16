//! Optional WinDivert / Zapret (winws.exe) kernel-level DPI bypass for ISPs
//! where user-space TLS/TCP splitting is blocked by TSPU.
//! Binaries are downloaded on demand into %APPDATA%/Volna/zapret so the main
//! Volna-Setup.exe stays lightweight and requires admin UAC only if activated.

use crate::models::WinDivertStatus;
use anyhow::{anyhow, Result};
use std::path::PathBuf;
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const ZAPRET_RAW_BASE: &str = "https://raw.githubusercontent.com/bol-van/zapret-win-bundle/12ca9245f2bac518ad412268e1387698f12e89d5/zapret-winws";
const REQUIRED_FILES: [&str; 4] = ["winws.exe", "WinDivert.dll", "WinDivert64.sys", "cygwin1.dll"];

/// SHA-256 файлов на закреплённом коммите выше: файлы запускаются от
/// администратора (и грузят драйвер в ядро), поэтому проверяем целостность.
const REQUIRED_HASHES: [(&str, &str); 4] = [
    (
        "winws.exe",
        "2da71e80878dc270ac83f5893ecbb841f9752a57f1da8ff9325636b4346bc632",
    ),
    (
        "WinDivert.dll",
        "16abd6a029e65557c6a309bea7b13bf81fff4e193567582e1cddbf6719f323e0",
    ),
    (
        "WinDivert64.sys",
        "8da085332782708d8767bcace5327a6ec7283c17cfb85e40b03cd2323a90ddc2",
    ),
    (
        "cygwin1.dll",
        "103104a52e5293ce418944725df19e2bf81ad9269b9a120d71d39028e821499b",
    ),
];

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn expected_hash(file: &str) -> Option<&'static str> {
    REQUIRED_HASHES
        .iter()
        .find(|(name, _)| *name == file)
        .map(|(_, hash)| *hash)
}

fn file_hash_ok(path: &std::path::Path, file: &str) -> bool {
    let Some(expected) = expected_hash(file) else {
        return true;
    };
    std::fs::read(path)
        .map(|bytes| bytes.len() > 1024 && sha256_hex(&bytes) == expected)
        .unwrap_or(false)
}

const MUSIC_HOSTS: &str = "\
soundcloud.com
api-v2.soundcloud.com
api.soundcloud.com
sndcdn.com
cf-media.sndcdn.com
cf-hls-media.sndcdn.com
a-v2.sndcdn.com
i1.sndcdn.com
spotify.com
open.spotify.com
api.spotify.com
api-partner.spotify.com
spclient.wg.spotify.com
scdn.co
spotifycdn.com
youtube.com
www.youtube.com
googlevideo.com
ytimg.com
deezer.com
api.deezer.com
dzcdn.net
genius.com
www.genius.com
api.genius.com
assets.genius.com
";

pub fn zapret_dir() -> PathBuf {
    let mut base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.push("Volna");
    base.push("zapret");
    base
}

pub fn ensure_hostlist() -> Result<PathBuf> {
    let dir = zapret_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("volna-hosts.txt");
    std::fs::write(&path, MUSIC_HOSTS)?;
    Ok(path)
}

pub fn is_installed() -> bool {
    let dir = zapret_dir();
    REQUIRED_FILES.iter().all(|f| {
        std::fs::metadata(dir.join(f))
            .map(|m| m.len() > 1024)
            .unwrap_or(false)
    })
}

fn pid_file() -> PathBuf {
    zapret_dir().join("volna-winws.pid")
}

fn read_our_pid() -> Option<u32> {
    std::fs::read_to_string(pid_file())
        .ok()?
        .trim()
        .parse::<u32>()
        .ok()
}

fn pid_is_alive(pid: u32) -> bool {
    #[cfg(target_os = "windows")]
    {
        let out = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Ok(o) = out {
            let txt = String::from_utf8_lossy(&o.stdout).to_ascii_lowercase();
            return txt.contains("winws.exe");
        }
    }
    let _ = pid;
    false
}

fn any_winws_named() -> bool {
    #[cfg(target_os = "windows")]
    {
        let out = Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq winws.exe", "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Ok(o) = out {
            let txt = String::from_utf8_lossy(&o.stdout).to_ascii_lowercase();
            return txt.contains("winws.exe");
        }
    }
    false
}

/// PID-ы winws.exe, запущенных именно из нашего каталога zapret (а не чужих
/// копий zapret/winws, которые пользователь мог запустить сам).
fn our_winws_pids() -> Vec<u32> {
    #[cfg(target_os = "windows")]
    {
        let winws = zapret_dir().join("winws.exe");
        let ps = format!(
            "Get-Process winws -ErrorAction SilentlyContinue | Where-Object {{ $_.Path -ieq '{}' }} | ForEach-Object {{ $_.Id }}",
            winws.to_string_lossy().replace('\'', "''")
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Ok(o) = out {
            return String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| l.trim().parse::<u32>().ok())
                .collect();
        }
    }
    Vec::new()
}

pub fn is_running() -> bool {
    if !any_winws_named() {
        return false;
    }
    if let Some(pid) = read_our_pid() {
        if pid_is_alive(pid) {
            return true;
        }
    }
    !our_winws_pids().is_empty()
}

pub fn status(preset: &str) -> WinDivertStatus {
    WinDivertStatus {
        installed: is_installed(),
        running: is_running(),
        preset: normalize_preset(preset).to_string(),
        dir: zapret_dir().to_string_lossy().to_string(),
    }
}

pub fn normalize_preset(preset: &str) -> &'static str {
    match preset.trim() {
        "fake_disorder" => "fake_disorder",
        "split_badsum" => "split_badsum",
        _ => "fake_multisplit",
    }
}

pub async fn download_binaries(client: &reqwest::Client) -> Result<()> {
    let dir = zapret_dir();
    std::fs::create_dir_all(&dir)?;
    let dl_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .user_agent("Volna/0.2.4")
        .build()
        .unwrap_or_else(|_| client.clone());

    for file in REQUIRED_FILES {
        let dst = dir.join(file);
        if std::fs::metadata(&dst).map(|m| m.len() > 1024).unwrap_or(false) && file_hash_ok(&dst, file) {
            continue;
        }
        let url = format!("{ZAPRET_RAW_BASE}/{file}");
        let resp = dl_client
            .get(&url)
            .send()
            .await
            .map_err(|e| anyhow!("Не удалось скачать {file}: {e}"))?;
        if !resp.status().is_success() {
            return Err(anyhow!("GitHub вернул HTTP {} при скачивании {file}", resp.status()));
        }
        let bytes = resp.bytes().await?;
        if bytes.len() < 1024 {
            return Err(anyhow!("Файл {file} повреждён (слишком мал)"));
        }
        if let Some(expected) = expected_hash(file) {
            let got = sha256_hex(&bytes);
            if got != expected {
                let _ = std::fs::remove_file(&dst);
                return Err(anyhow!(
                    "Файл {file} не прошёл проверку целостности (SHA-256 {got} != {expected})"
                ));
            }
        }
        std::fs::write(&dst, &bytes)?;
    }
    let _ = ensure_hostlist();
    Ok(())
}

fn preset_args(preset: &str, hostlist_path: &str) -> Vec<String> {
    let base = vec![
        "--wf-tcp=443".to_string(),
        "--wf-udp=443".to_string(),
        format!("--hostlist={hostlist_path}"),
    ];
    let mut args = base;
    match normalize_preset(preset) {
        "fake_disorder" => {
            args.extend([
                "--dpi-desync=fake,disorder2".to_string(),
                "--dpi-desync-repeats=6".to_string(),
                "--dpi-desync-fooling=md5sig,badseq".to_string(),
                "--dpi-desync-split-pos=1,sniext+1".to_string(),
            ]);
        }
        "split_badsum" => {
            args.extend([
                "--dpi-desync=fake,multisplit".to_string(),
                "--dpi-desync-repeats=8".to_string(),
                "--dpi-desync-fooling=badsum".to_string(),
                "--dpi-desync-split-pos=1,sniext+1,midsld".to_string(),
            ]);
        }
        _ => {
            args.extend([
                "--dpi-desync=fake,multisplit".to_string(),
                "--dpi-desync-repeats=6".to_string(),
                "--dpi-desync-fooling=md5sig".to_string(),
                "--dpi-desync-split-seqovl=2".to_string(),
                "--dpi-desync-split-pos=1,midsld".to_string(),
            ]);
        }
    }
    args
}

pub fn start(preset: &str) -> Result<()> {
    if !is_installed() {
        return Err(anyhow!("Компоненты WinDivert не скачаны"));
    }
    {
        // Проверяем целостность прямо перед запуском от администратора.
        let dir = zapret_dir();
        for file in REQUIRED_FILES {
            if !file_hash_ok(&dir.join(file), file) {
                return Err(anyhow!(
                    "Файл {file} не прошёл проверку целостности — переустановите компоненты WinDivert"
                ));
            }
        }
    }
    let hostlist = ensure_hostlist()?;
    stop()?;

    #[cfg(target_os = "windows")]
    {
        let dir = zapret_dir();
        let winws = dir.join("winws.exe");
        let args = preset_args(preset, &hostlist.to_string_lossy());
        let ps_args = args
            .iter()
            .map(|a| format!("'{}'", a.replace('\'', "''")))
            .collect::<Vec<_>>()
            .join(",");
        let ps = format!(
            "$p = Start-Process -FilePath '{}' -ArgumentList @({}) -WorkingDirectory '{}' -Verb RunAs -WindowStyle Hidden -PassThru; Write-Output $p.Id",
            winws.to_string_lossy().replace('\'', "''"),
            ps_args,
            dir.to_string_lossy().replace('\'', "''"),
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| anyhow!("Не удалось запустить winws.exe: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(anyhow!("Запуск WinDivert отменён или не удался: {}", err.trim()));
        }
        let launched_pid = String::from_utf8_lossy(&out.stdout)
            .lines()
            .rev()
            .find_map(|l| l.trim().parse::<u32>().ok());
        if let Some(pid) = launched_pid {
            let _ = std::fs::write(pid_file(), pid.to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(450));
        if !is_running() {
            let _ = std::fs::remove_file(pid_file());
            return Err(anyhow!("winws.exe не запустился (проверьте права администратора или антивирус)"));
        }
        return Ok(());
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err(anyhow!("WinDivert поддерживается только на Windows"))
    }
}

pub fn stop() -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        let mut pids: Vec<u32> = Vec::new();
        if let Some(pid) = read_our_pid() {
            if pid_is_alive(pid) {
                pids.push(pid);
            }
        }
        if any_winws_named() {
            pids.extend(our_winws_pids());
        }
        pids.sort_unstable();
        pids.dedup();
        if pids.is_empty() {
            let _ = std::fs::remove_file(pid_file());
            return Ok(());
        }

        // 1) Пытаемся остановить без повышения прав.
        for pid in &pids {
            let _ = Command::new("taskkill")
                .args(["/F", "/PID", &pid.to_string()])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        std::thread::sleep(std::time::Duration::from_millis(200));

        // 2) Оставшиеся (запущенные от админа) — точечно через UAC, только наши PID.
        let survivors: Vec<u32> = pids.into_iter().filter(|p| pid_is_alive(*p)).collect();
        if !survivors.is_empty() {
            let mut list = vec!["'/F'".to_string()];
            for pid in &survivors {
                list.push(format!("'/PID','{pid}'"));
            }
            let ps = format!(
                "Start-Process taskkill -ArgumentList {} -Verb RunAs -WindowStyle Hidden -Wait",
                list.join(",")
            );
            let _ = Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        let _ = std::fs::remove_file(pid_file());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_hex_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn hashes_are_pinned_for_all_required_files() {
        for file in REQUIRED_FILES {
            let h = expected_hash(file).unwrap_or_else(|| panic!("no hash for {file}"));
            assert_eq!(h.len(), 64, "{file} hash must be sha256 hex");
        }
    }
}
