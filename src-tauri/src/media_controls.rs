#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod imp {
    use once_cell::sync::OnceCell;
    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig,
    };
    use std::sync::mpsc::{self, Sender};
    use std::time::Duration;
    use tauri::{Emitter, Manager};

    enum MediaCmd {
        SetTrack {
            title: String,
            artist: String,
            album: Option<String>,
            cover_url: Option<String>,
            duration_ms: u64,
        },
        SetPlayback {
            playing: bool,
            position_ms: u64,
        },
    }

    static TX: OnceCell<Sender<MediaCmd>> = OnceCell::new();

    pub fn init(window: &tauri::WebviewWindow) {
        if TX.get().is_some() {
            return;
        }
        let app_handle = window.app_handle().clone();

        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let config = PlatformConfig {
            dbus_name: "dev.volna.music",
            display_name: "Volna",
            hwnd: None,
        };

        let (tx, rx) = mpsc::channel::<MediaCmd>();

        // On macOS and Windows, AppKit MediaPlayer / Win32 SetWindowSubclass objects must be
        // created on the main UI thread so native Control Center / SMTC controls work reliably.
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            let _ = TX.set(tx);
            let win_clone = window.clone();
            let win_for_hwnd = window.clone();
            let _ = win_clone.run_on_main_thread(move || {
                #[cfg(target_os = "windows")]
                let cfg_hwnd = win_for_hwnd.hwnd().ok().map(|h| h.0 as *mut std::ffi::c_void);
                #[cfg(not(target_os = "windows"))]
                let cfg_hwnd: Option<*mut std::ffi::c_void> = {
                    let _ = &win_for_hwnd;
                    None
                };
                let cfg = PlatformConfig {
                    dbus_name: "dev.volna.music",
                    display_name: "Volna",
                    hwnd: cfg_hwnd,
                };
                let Ok(mut controls) = MediaControls::new(cfg) else {
                    return;
                };
                let app_ev = app_handle.clone();
                let _ = controls.attach(move |event: MediaControlEvent| {
                    emit_event(&app_ev, event);
                });
                // Leak intentionally so the OS Now Playing registration lives as long as the app
                let controls_ptr = Box::into_raw(Box::new(controls)) as usize;
                let app_pump = app_handle.clone();
                std::thread::spawn(move || {
                    while let Ok(cmd) = rx.recv() {
                        let app_inner = app_pump.clone();
                        let _ = app_inner.run_on_main_thread(move || unsafe {
                            let c = &mut *(controls_ptr as *mut MediaControls);
                            apply_cmd(c, cmd);
                        });
                    }
                });
            });
        }

        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = TX.set(tx);
            let hwnd_raw = config.hwnd.map(|p| p as usize);
            std::thread::spawn(move || {
                let cfg = PlatformConfig {
                    dbus_name: config.dbus_name,
                    display_name: config.display_name,
                    hwnd: hwnd_raw.map(|u| u as *mut std::ffi::c_void),
                };
                let Ok(mut controls) = MediaControls::new(cfg) else {
                    return;
                };
                let app_ev = app_handle.clone();
                let _ = controls.attach(move |event: MediaControlEvent| {
                    emit_event(&app_ev, event);
                });
                while let Ok(cmd) = rx.recv() {
                    apply_cmd(&mut controls, cmd);
                }
            });
        }
    }

    fn emit_event(app: &tauri::AppHandle, event: MediaControlEvent) {
        let payload = match event {
            MediaControlEvent::Play => "play".to_string(),
            MediaControlEvent::Pause => "pause".to_string(),
            MediaControlEvent::Toggle => "play_pause".to_string(),
            MediaControlEvent::Next => "next_track".to_string(),
            MediaControlEvent::Previous => "prev_track".to_string(),
            MediaControlEvent::SetPosition(MediaPosition(dur)) => {
                format!("seek:{:.3}", dur.as_secs_f64())
            }
            _ => return,
        };
        let _ = app.emit_to("main", "media-control", payload);
    }

    fn apply_cmd(controls: &mut MediaControls, cmd: MediaCmd) {
        match cmd {
            MediaCmd::SetTrack {
                title,
                artist,
                album,
                cover_url,
                duration_ms,
            } => {
                let meta = MediaMetadata {
                    title: Some(&title),
                    artist: Some(&artist),
                    album: album.as_deref(),
                    cover_url: cover_url.as_deref(),
                    duration: if duration_ms > 0 {
                        Some(Duration::from_millis(duration_ms))
                    } else {
                        None
                    },
                };
                let _ = controls.set_metadata(meta);
            }
            MediaCmd::SetPlayback {
                playing,
                position_ms,
            } => {
                let progress = Some(MediaPosition(Duration::from_millis(position_ms)));
                let state = if playing {
                    MediaPlayback::Playing { progress }
                } else {
                    MediaPlayback::Paused { progress }
                };
                let _ = controls.set_playback(state);
            }
        }
    }

    pub fn set_track(
        title: &str,
        artist: &str,
        album: Option<&str>,
        cover_url: Option<&str>,
        duration_ms: u64,
    ) {
        if let Some(tx) = TX.get() {
            let _ = tx.send(MediaCmd::SetTrack {
                title: title.to_string(),
                artist: artist.to_string(),
                album: album.map(|s| s.to_string()),
                cover_url: cover_url.map(|s| s.to_string()),
                duration_ms,
            });
        }
    }

    pub fn set_playback(playing: bool, position_ms: u64) {
        if let Some(tx) = TX.get() {
            let _ = tx.send(MediaCmd::SetPlayback {
                playing,
                position_ms,
            });
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
mod imp {
    pub fn init(_window: &tauri::WebviewWindow) {}
    pub fn set_track(
        _title: &str,
        _artist: &str,
        _album: Option<&str>,
        _cover_url: Option<&str>,
        _duration_ms: u64,
    ) {
    }
    pub fn set_playback(_playing: bool, _position_ms: u64) {}
}

pub use imp::{init, set_playback, set_track};
