#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use tauri::Manager;

static VOLNA_EXE: &[u8] = include_bytes!("../../../src-tauri/target/release/volna.exe");
const GITHUB_RELEASE_API: &str = "https://api.github.com/repos/deloriantype/volna/releases/latest";

#[derive(Serialize)]
struct InstallStatus {
    installed: bool,
    install_dir: String,
    installed_version: Option<String>,
}

fn default_dir() -> PathBuf {
    let mut base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
    base.push("Programs");
    base.push("Volna");
    base
}

#[cfg(target_os = "windows")]
fn read_reg_str(value_name: &str) -> Option<String> {
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let reg_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Volna";
    let out = Command::new("reg")
        .args(["query", reg_key, "/v", value_name])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if line.contains(value_name) {
            if let Some(pos) = line.find("REG_SZ") {
                let val = line[pos + 6..].trim().to_string();
                if !val.is_empty() {
                    return Some(val);
                }
            }
        }
    }
    None
}

#[tauri::command]
fn get_default_install_dir() -> String {
    default_dir().to_string_lossy().to_string()
}

#[tauri::command]
fn get_install_status() -> InstallStatus {
    #[cfg(target_os = "windows")]
    {
        if let Some(loc) = read_reg_str("InstallLocation") {
            let p = PathBuf::from(&loc);
            if p.join("volna.exe").exists() {
                return InstallStatus {
                    installed: true,
                    install_dir: loc,
                    installed_version: read_reg_str("DisplayVersion"),
                };
            }
        }
    }
    let def = default_dir();
    let installed = def.join("volna.exe").exists();
    InstallStatus {
        installed,
        install_dir: def.to_string_lossy().to_string(),
        installed_version: if installed { Some(env!("CARGO_PKG_VERSION").to_string()) } else { None },
    }
}

#[tauri::command]
async fn pick_install_dir(app: tauri::AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let folder = app.dialog().file().blocking_pick_folder();
    folder.map(|p| p.to_string())
}

fn kill_volna() {
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", "volna.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        std::thread::sleep(std::time::Duration::from_millis(260));
    }
}

fn write_registry(dir_str: &str, exe_str: &str, setup_str: &str, version: &str) {
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let reg_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Volna";
        let pairs = [
            ("DisplayName", "Volna"),
            ("DisplayVersion", version),
            ("Publisher", "Volna"),
            ("InstallLocation", dir_str),
            ("DisplayIcon", exe_str),
            ("UninstallString", setup_str),
        ];
        for (k, v) in pairs {
            let _ = Command::new("reg")
                .args(["add", reg_key, "/v", k, "/t", "REG_SZ", "/d", v, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }

        let proto_key = r"HKCU\Software\Classes\volna";
        let _ = Command::new("reg")
            .args(["add", proto_key, "/ve", "/t", "REG_SZ", "/d", "URL:Volna Music Protocol", "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let _ = Command::new("reg")
            .args(["add", proto_key, "/v", "URL Protocol", "/t", "REG_SZ", "/d", "", "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let _ = Command::new("reg")
            .args(["add", r"HKCU\Software\Classes\volna\DefaultIcon", "/ve", "/t", "REG_SZ", "/d", &format!("\"{exe_str}\",0"), "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let _ = Command::new("reg")
            .args(["add", r"HKCU\Software\Classes\volna\shell\open\command", "/ve", "/t", "REG_SZ", "/d", &format!("\"{exe_str}\" \"%1\""), "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
}

#[tauri::command]
async fn run_install(
    install_dir: String,
    desktop_shortcut: bool,
    start_menu_shortcut: bool,
    launch_after: bool,
) -> Result<String, String> {
    let dir = PathBuf::from(install_dir.trim());
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку: {e}"))?;
    let exe_path = dir.join("volna.exe");
    let setup_copy = dir.join("Volna-Setup.exe");

    kill_volna();

    std::fs::write(&exe_path, VOLNA_EXE)
        .map_err(|e| format!("Не удалось записать volna.exe (закройте Volna и повторите): {e}"))?;

    if let Ok(cur_exe) = std::env::current_exe() {
        if cur_exe != setup_copy {
            let _ = std::fs::copy(&cur_exe, &setup_copy);
        }
    }

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let exe_str = exe_path.to_string_lossy().to_string();
        let dir_str = dir.to_string_lossy().to_string();
        let setup_str = setup_copy.to_string_lossy().to_string();

        if desktop_shortcut {
            if let Some(desktop) = dirs::desktop_dir() {
                let lnk = desktop.join("Volna.lnk");
                create_shortcut(&lnk.to_string_lossy(), &exe_str, &dir_str, CREATE_NO_WINDOW);
            }
        }
        if start_menu_shortcut {
            if let Some(mut start) = dirs::data_dir() {
                start.push("Microsoft");
                start.push("Windows");
                start.push("Start Menu");
                start.push("Programs");
                let _ = std::fs::create_dir_all(&start);
                let lnk = start.join("Volna.lnk");
                create_shortcut(&lnk.to_string_lossy(), &exe_str, &dir_str, CREATE_NO_WINDOW);
            }
        }
        if let Some(mut pinned) = dirs::data_dir() {
            pinned.push("Microsoft");
            pinned.push("Internet Explorer");
            pinned.push("Quick Launch");
            pinned.push("User Pinned");
            pinned.push("TaskBar");
            let lnk = pinned.join("Volna.lnk");
            if lnk.exists() {
                create_shortcut(&lnk.to_string_lossy(), &exe_str, &dir_str, CREATE_NO_WINDOW);
            }
        }

        write_registry(&dir_str, &exe_str, &setup_str, env!("CARGO_PKG_VERSION"));

        // Сброс кэша иконок Windows, чтобы ярлыки и панель задач сразу показали новую иконку
        let _ = Command::new("ie4uinit.exe")
            .arg("-show")
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }

    if launch_after {
        let _ = Command::new(&exe_path).spawn();
    }

    Ok(exe_path.to_string_lossy().to_string())
}

#[tauri::command]
async fn update_from_github(
    app: tauri::AppHandle,
    install_dir: String,
    launch_after: bool,
) -> Result<String, String> {
    let dir = PathBuf::from(install_dir.trim());
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось открыть папку: {e}"))?;
    let exe_path = dir.join("volna.exe");
    let setup_copy = dir.join("Volna-Setup.exe");

    let client = reqwest::Client::builder()
        .user_agent(concat!("Volna-Setup/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;

    let mut remote_bytes: Option<Vec<u8>> = None;
    let mut remote_is_setup = false;
    let mut remote_tag = String::from(env!("CARGO_PKG_VERSION"));

    if let Ok(resp) = client.get(GITHUB_RELEASE_API).send().await {
        if resp.status().is_success() {
            if let Ok(json) = resp.json::<Value>().await {
                if let Some(tag) = json.get("tag_name").and_then(|t| t.as_str()) {
                    remote_tag = tag.trim_start_matches('v').to_string();
                }
                if let Some(assets) = json.get("assets").and_then(|a| a.as_array()) {
                    let pick_asset = |pred: &dyn Fn(&str) -> bool| -> Option<String> {
                        assets.iter().find_map(|a| {
                            let name = a.get("name")?.as_str()?.to_lowercase();
                            if pred(&name) {
                                a.get("browser_download_url")?.as_str().map(|s| s.to_string())
                            } else {
                                None
                            }
                        })
                    };
                    let (asset_url, is_setup) = if let Some(u) = pick_asset(&|n| {
                        n == "volna.exe" || (n.contains("volna") && n.ends_with(".exe") && !n.contains("setup"))
                    }) {
                        (Some(u), false)
                    } else {
                        (pick_asset(&|n| n.ends_with(".exe")), true)
                    };
                    if let Some(dl_url) = asset_url {
                        if let Ok(bin_resp) = client.get(&dl_url).send().await {
                            if bin_resp.status().is_success() {
                                if let Ok(bytes) = bin_resp.bytes().await {
                                    if bytes.len() > 100_000 {
                                        remote_bytes = Some(bytes.to_vec());
                                        remote_is_setup = is_setup;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(bytes) = remote_bytes {
        if remote_is_setup {
            let setup_tmp = std::env::temp_dir().join("Volna-Setup-Update.exe");
            std::fs::write(&setup_tmp, &bytes).map_err(|e| format!("Ошибка записи: {e}"))?;
            let mut cmd = Command::new(&setup_tmp);
            if launch_after {
                cmd.arg("--auto-update").arg("--dir").arg(&dir);
            }
            let _ = cmd.spawn();
            app.exit(0);
            return Ok(format!("Запущен новый установщик v{remote_tag}"));
        }

        kill_volna();
        std::fs::write(&exe_path, bytes).map_err(|e| format!("Ошибка записи: {e}"))?;
        write_registry(
            &dir.to_string_lossy(),
            &exe_path.to_string_lossy(),
            &setup_copy.to_string_lossy(),
            &remote_tag,
        );
        if launch_after {
            let _ = Command::new(&exe_path).spawn();
        }
        return Ok(format!("Обновлено с GitHub (v{remote_tag}): {}", exe_path.display()));
    }

    kill_volna();
    std::fs::write(&exe_path, VOLNA_EXE).map_err(|e| format!("Ошибка записи: {e}"))?;
    write_registry(
        &dir.to_string_lossy(),
        &exe_path.to_string_lossy(),
        &setup_copy.to_string_lossy(),
        &remote_tag,
    );
    if launch_after {
        let _ = Command::new(&exe_path).spawn();
    }

    Ok(format!("Обновлено из локального пакета (v{remote_tag}): {}", exe_path.display()))
}

#[tauri::command]
async fn uninstall_app(install_dir: String, remove_data: bool) -> Result<(), String> {
    kill_volna();

    let dir = PathBuf::from(install_dir.trim());
    let exe_path = dir.join("volna.exe");
    if exe_path.exists() {
        std::fs::remove_file(&exe_path).map_err(|e| format!("Не удалось удалить volna.exe: {e}"))?;
    }

    let cur_exe = std::env::current_exe().ok();
    let setup_copy = dir.join("Volna-Setup.exe");
    if setup_copy.exists() && cur_exe.as_ref() != Some(&setup_copy) {
        let _ = std::fs::remove_file(&setup_copy);
    }

    // Try removing install dir if empty
    let _ = std::fs::remove_dir(&dir);

    if let Some(desktop) = dirs::desktop_dir() {
        let _ = std::fs::remove_file(desktop.join("Volna.lnk"));
    }
    if let Some(mut start) = dirs::data_dir() {
        start.push("Microsoft");
        start.push("Windows");
        start.push("Start Menu");
        start.push("Programs");
        let _ = std::fs::remove_file(start.join("Volna.lnk"));
    }

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let _ = Command::new("reg")
            .args(["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Volna", "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }

    if remove_data {
        if let Some(mut appdata) = dirs::data_dir() {
            appdata.push("Volna");
            if appdata.exists() {
                let _ = std::fs::remove_dir_all(&appdata);
            }
        }
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn create_shortcut(lnk_path: &str, target_exe: &str, work_dir: &str, flags: u32) {
    let ps = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Save()",
        lnk_path.replace('\'', "''"),
        target_exe.replace('\'', "''"),
        work_dir.replace('\'', "''"),
        target_exe.replace('\'', "''")
    );
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .creation_flags(flags)
        .output();
}

#[tauri::command]
fn launch_installed(exe_path: String) {
    let _ = Command::new(exe_path).spawn();
}

#[cfg(target_os = "windows")]
mod win_round {
    #[repr(C)]
    struct OsVersionInfoExW {
        dw_os_version_info_size: u32,
        dw_major_version: u32,
        dw_minor_version: u32,
        dw_build_number: u32,
        dw_platform_id: u32,
        sz_csd_version: [u16; 128],
        w_service_pack_major: u16,
        w_service_pack_minor: u16,
        w_suite_mask: u16,
        w_product_type: u8,
        w_reserved: u8,
    }
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(lp_version_information: *mut OsVersionInfoExW) -> i32;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, dw_attribute: u32, pv_attribute: *const u32, cb_attribute: u32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> isize;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowRect(hwnd: isize, lp_rect: *mut Rect) -> i32;
        fn SetWindowRgn(hwnd: isize, hrgn: isize, b_redraw: i32) -> i32;
    }

    fn is_win11() -> bool {
        unsafe {
            let mut info: OsVersionInfoExW = std::mem::zeroed();
            info.dw_os_version_info_size = std::mem::size_of::<OsVersionInfoExW>() as u32;
            RtlGetVersion(&mut info) == 0 && info.dw_major_version >= 10 && info.dw_build_number >= 22000
        }
    }

    pub fn apply_rounded_corners(window: &tauri::WebviewWindow, radius_logical: f64) {
        if let Ok(hwnd) = window.hwnd() {
            let raw = hwnd.0 as isize;
            unsafe {
                if is_win11() {
                    let pref: u32 = 2; // DWMWCP_ROUND
                    let _ = DwmSetWindowAttribute(raw, 33, &pref, 4);
                } else {
                    let mut rc = Rect { left: 0, top: 0, right: 0, bottom: 0 };
                    if GetWindowRect(raw, &mut rc) != 0 {
                        let w = (rc.right - rc.left).max(1);
                        let h = (rc.bottom - rc.top).max(1);
                        let sf = window.scale_factor().unwrap_or(1.0);
                        let d = ((radius_logical * sf).round() as i32 * 2).max(2);
                        let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, d, d);
                        if rgn != 0 {
                            SetWindowRgn(raw, rgn, 1);
                        }
                    }
                }
            }
        }
    }
}

#[tauri::command]
fn close_installer(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    #[cfg(target_os = "windows")]
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,SpareRendererForSitePerProcess,BackForwardCache,AudioServiceOutOfProcess --enable-features=MemorySaverModeAvailable --renderer-process-limit=1 --disk-cache-size=52428800 --media-cache-size=26214400 --js-flags=--max-old-space-size=512 --disable-background-networking --disable-component-update --disable-default-apps",
        );
    }
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--auto-update") {
        let mut custom_dir: Option<String> = None;
        let mut i = 0;
        while i < args.len() {
            if args[i] == "--dir" && i + 1 < args.len() {
                custom_dir = Some(args[i + 1].clone());
                break;
            }
            i += 1;
        }
        let target_dir = custom_dir
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                #[cfg(target_os = "windows")]
                {
                    read_reg_str("InstallLocation")
                        .filter(|s| !s.trim().is_empty())
                        .map(PathBuf::from)
                }
                #[cfg(not(target_os = "windows"))]
                {
                    None
                }
            })
            .unwrap_or_else(default_dir);

        let _ = std::fs::create_dir_all(&target_dir);
        let exe_path = target_dir.join("volna.exe");
        let setup_copy = target_dir.join("Volna-Setup.exe");

        kill_volna();
        let mut written = false;
        for _ in 0..15 {
            if std::fs::write(&exe_path, VOLNA_EXE).is_ok() {
                written = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(180));
        }

        if written {
            if let Ok(cur_exe) = std::env::current_exe() {
                if cur_exe != setup_copy {
                    let _ = std::fs::copy(&cur_exe, &setup_copy);
                }
            }
            #[cfg(target_os = "windows")]
            {
                const CREATE_NO_WINDOW: u32 = 0x08000000;
                let exe_str = exe_path.to_string_lossy().to_string();
                let dir_str = target_dir.to_string_lossy().to_string();
                let setup_str = setup_copy.to_string_lossy().to_string();
                write_registry(&dir_str, &exe_str, &setup_str, env!("CARGO_PKG_VERSION"));
                let _ = Command::new("ie4uinit.exe")
                    .arg("-show")
                    .creation_flags(CREATE_NO_WINDOW)
                    .output();
            }
            let _ = Command::new(&exe_path).spawn();
        }
        std::process::exit(if written { 0 } else { 1 });
    }

    #[cfg(target_os = "windows")]
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,SpareRendererForSitePerProcess,BackForwardCache",
        );
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            #[cfg(target_os = "windows")]
            if let Some(w) = app.get_webview_window("main") {
                win_round::apply_rounded_corners(&w, 18.0);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_default_install_dir,
            get_install_status,
            pick_install_dir,
            run_install,
            update_from_github,
            uninstall_app,
            launch_installed,
            close_installer
        ])
        .run(tauri::generate_context!())
        .expect("error running Volna Setup");
}
