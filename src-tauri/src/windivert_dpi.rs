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

#[cfg(target_os = "windows")]
const VOLNA_WINWS_NAME: &str = "volna-winws.exe";

#[cfg(target_os = "windows")]
const ZAPRET_RAW_BASE: &str = "https://github.com/bol-van/zapret-win-bundle/raw/12ca9245f2bac518ad412268e1387698f12e89d5/zapret-winws";
#[cfg(target_os = "windows")]
const REQUIRED_FILES: [(&str, &str); 4] = [
    ("winws.exe", "2da71e80878dc270ac83f5893ecbb841f9752a57f1da8ff9325636b4346bc632"),
    ("WinDivert.dll", "16abd6a029e65557c6a309bea7b13bf81fff4e193567582e1cddbf6719f323e0"),
    ("WinDivert64.sys", "8da085332782708d8767bcace5327a6ec7283c17cfb85e40b03cd2323a90ddc2"),
    ("cygwin1.dll", "103104a52e5293ce418944725df19e2bf81ad9269b9a120d71d39028e821499b"),
];

#[cfg(target_os = "windows")]
fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let actual = hex::encode(hasher.finalize());
    actual.eq_ignore_ascii_case(expected_hex)
}

#[cfg(target_os = "windows")]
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
workers.dev
volna-cloud.kyuispanec.workers.dev
volnamusic.online
eu.volnamusic.online
ru.volnamusic.online
discord.com
cdn.discordapp.com
t.me
";

pub fn zapret_dir() -> PathBuf {
    let mut base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.push("Volna");
    base.push("zapret");
    base
}

#[cfg(target_os = "windows")]
pub fn ensure_hostlist() -> Result<PathBuf> {
    let dir = zapret_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("volna-hosts.txt");
    std::fs::write(&path, MUSIC_HOSTS)?;
    Ok(path)
}

pub fn is_installed() -> bool {
    #[cfg(target_os = "windows")]
    {
        let dir = zapret_dir();
        return REQUIRED_FILES.iter().all(|(f, _)| dir.join(f).exists());
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

#[cfg(target_os = "windows")]
fn tasklist_has(image_name: &str) -> bool {
    let filter = format!("IMAGENAME eq {image_name}");
    let out = Command::new("tasklist")
        .args(["/FI", &filter, "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if let Ok(o) = out {
        let txt = String::from_utf8_lossy(&o.stdout).to_ascii_lowercase();
        return txt.contains(&image_name.to_ascii_lowercase());
    }
    false
}

pub fn is_own_running() -> bool {
    #[cfg(target_os = "windows")]
    {
        return tasklist_has(VOLNA_WINWS_NAME);
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn is_external_zapret_running() -> bool {
    #[cfg(target_os = "windows")]
    {
        return tasklist_has("winws.exe");
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn is_running() -> bool {
    is_own_running() || is_external_zapret_running()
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
    #[cfg(not(target_os = "windows"))]
    {
        let _ = client;
        Err(anyhow!("WinDivert доступен только на Windows"))
    }
    #[cfg(target_os = "windows")]
    {
        let dir = zapret_dir();
        std::fs::create_dir_all(&dir)?;
        let dl_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(45))
            .user_agent("Volna/0.2.4")
            .build()
            .unwrap_or_else(|_| client.clone());

        for (file, expected_hash) in REQUIRED_FILES {
            let dst = dir.join(file);
            if dst.exists() {
                if let Ok(existing) = std::fs::read(&dst) {
                    if verify_sha256(&existing, expected_hash) {
                        continue;
                    }
                }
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
            if (file.ends_with(".exe") || file.ends_with(".dll") || file.ends_with(".sys"))
                && !bytes.starts_with(b"MZ")
            {
                return Err(anyhow!("Файл {file} не является валидным PE-бинарником"));
            }
            if !verify_sha256(&bytes, expected_hash) {
                return Err(anyhow!("Ошибка проверки SHA-256 файла {file}"));
            }
            std::fs::write(&dst, &bytes)?;
        }
        let _ = ensure_hostlist();
        Ok(())
    }
}

#[cfg(target_os = "windows")]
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
    #[cfg(target_os = "windows")]
    {
        if !is_installed() {
            return Err(anyhow!("Компоненты WinDivert не скачаны"));
        }
        let dir = zapret_dir();
        for (file, expected_hash) in REQUIRED_FILES {
            let bytes = std::fs::read(dir.join(file))
                .map_err(|_| anyhow!("Не удалось прочитать {file} для проверки SHA-256"))?;
            if !verify_sha256(&bytes, expected_hash) {
                return Err(anyhow!("Несовпадение SHA-256 для {file} — переустановите WinDivert"));
            }
        }
        let hostlist = ensure_hostlist()?;
        stop()?;
        let winws = dir.join(VOLNA_WINWS_NAME);
        let need_copy = match std::fs::read(&winws) {
            Ok(bytes) => !verify_sha256(&bytes, REQUIRED_FILES[0].1),
            Err(_) => true,
        };
        if need_copy {
            std::fs::copy(dir.join("winws.exe"), &winws)?;
        }
        let args = preset_args(preset, &hostlist.to_string_lossy());
        let ps_args = args
            .iter()
            .map(|a| format!("'{}'", a.replace('\'', "''")))
            .collect::<Vec<_>>()
            .join(",");
        let ps = format!(
            "Start-Process -FilePath '{}' -ArgumentList @({}) -WorkingDirectory '{}' -Verb RunAs -WindowStyle Hidden",
            winws.to_string_lossy().replace('\'', "''"),
            ps_args,
            dir.to_string_lossy().replace('\'', "''"),
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| anyhow!("Не удалось запустить {VOLNA_WINWS_NAME}: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(anyhow!("Запуск WinDivert отменён или не удался: {}", err.trim()));
        }
        std::thread::sleep(std::time::Duration::from_millis(450));
        if !is_own_running() {
            return Err(anyhow!("{VOLNA_WINWS_NAME} не запустился (проверьте права администратора или антивирус)"));
        }
        return Ok(());
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = preset;
        Err(anyhow!("WinDivert поддерживается только на Windows"))
    }
}

pub fn stop() -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        if !is_own_running() {
            return Ok(());
        }
        let target_exe = zapret_dir()
            .join(VOLNA_WINWS_NAME)
            .to_string_lossy()
            .replace('\'', "''");
        let ps_stop = format!(
            "Get-CimInstance Win32_Process -Filter \"Name='{VOLNA_WINWS_NAME}'\" | Where-Object {{ $_.ExecutablePath -eq '{target_exe}' }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }}"
        );
        let encode_ps = |script: &str| -> String {
            use base64::Engine;
            let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
            base64::engine::general_purpose::STANDARD.encode(utf16)
        };
        let encoded_stop = encode_ps(&ps_stop);
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", &encoded_stop])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        std::thread::sleep(std::time::Duration::from_millis(200));
        if is_own_running() {
            let ps_elevated = format!(
                "Start-Process powershell -ArgumentList '-NoProfile','-WindowStyle','Hidden','-EncodedCommand','{encoded_stop}' -Verb RunAs -WindowStyle Hidden -Wait"
            );
            let encoded_elevated = encode_ps(&ps_elevated);
            let _ = Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", &encoded_elevated])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
    }
    Ok(())
}
