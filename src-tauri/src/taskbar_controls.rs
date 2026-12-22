#[cfg(target_os = "windows")]
mod imp {
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
    use std::sync::OnceLock;
    use tauri::{Emitter, Manager};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RPC_E_CHANGED_MODE, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HBITMAP, HDC,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        DefSubclassProc, ITaskbarList3, RemoveWindowSubclass, SetWindowSubclass, TaskbarList,
        THBF_ENABLED, THBN_CLICKED, THB_FLAGS, THB_ICON, THB_TOOLTIP, THUMBBUTTON,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIconIndirect, PostMessageW, RegisterWindowMessageW, HICON, ICONINFO, WM_APP,
        WM_COMMAND, WM_NCDESTROY,
    };

    const BTN_PREV: u32 = 1001;
    const BTN_PLAY_PAUSE: u32 = 1002;
    const BTN_NEXT: u32 = 1003;
    const WM_VOLNA_UPDATE_THUMBBAR: u32 = WM_APP + 0x41;
    const SUBCLASS_ID: usize = 0x564F4C4E;

    static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
    static WM_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
    static IS_PLAYING: AtomicBool = AtomicBool::new(false);
    static BUTTONS_ADDED: AtomicBool = AtomicBool::new(false);

    struct IconSet {
        prev: isize,
        play: isize,
        pause: isize,
        next: isize,
    }

    static ICONS: OnceLock<IconSet> = OnceLock::new();

    fn get_icons() -> &'static IconSet {
        ICONS.get_or_init(|| IconSet {
            prev: build_prev_icon().map(|h| h.0 as isize).unwrap_or(0),
            play: build_play_icon().map(|h| h.0 as isize).unwrap_or(0),
            pause: build_pause_icon().map(|h| h.0 as isize).unwrap_or(0),
            next: build_next_icon().map(|h| h.0 as isize).unwrap_or(0),
        })
    }

    fn set_px(buf: &mut [u8; 32 * 32 * 4], x: i32, y: i32, alpha: f32) {
        if !(0..32).contains(&x) || !(0..32).contains(&y) {
            return;
        }
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        let idx = ((y as usize) * 32 + (x as usize)) * 4;
        // Premultiplied BGRA (white = 255, 255, 255)
        buf[idx] = a;
        buf[idx + 1] = a;
        buf[idx + 2] = a;
        if a > buf[idx + 3] {
            buf[idx + 3] = a;
        }
    }

    fn fill_rect(buf: &mut [u8; 32 * 32 * 4], x0: i32, y0: i32, x1: i32, y1: i32) {
        for y in y0..y1 {
            for x in x0..x1 {
                set_px(buf, x, y, 1.0);
            }
        }
    }

    fn fill_triangle_right(buf: &mut [u8; 32 * 32 * 4], x0: f32, x1: f32, cy: f32, half_h: f32) {
        let w = (x1 - x0).max(1.0);
        for y in 0..32 {
            for x in 0..32 {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                if px >= x0 && px <= x1 {
                    let t = (px - x0) / w;
                    let max_dy = half_h * (1.0 - t);
                    let dy = (py - cy).abs();
                    if dy <= max_dy {
                        let edge = (max_dy - dy).clamp(0.0, 1.0);
                        set_px(buf, x, y, edge);
                    }
                }
            }
        }
    }

    fn fill_triangle_left(buf: &mut [u8; 32 * 32 * 4], x0: f32, x1: f32, cy: f32, half_h: f32) {
        let w = (x1 - x0).max(1.0);
        for y in 0..32 {
            for x in 0..32 {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                if px >= x0 && px <= x1 {
                    let t = (x1 - px) / w;
                    let max_dy = half_h * (1.0 - t);
                    let dy = (py - cy).abs();
                    if dy <= max_dy {
                        let edge = (max_dy - dy).clamp(0.0, 1.0);
                        set_px(buf, x, y, edge);
                    }
                }
            }
        }
    }

    fn create_rgba_icon(pixels: &[u8; 32 * 32 * 4]) -> Option<HICON> {
        unsafe {
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 32,
                biHeight: -32, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let hbm_color: HBITMAP =
                CreateDIBSection(HDC::default(), &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            if bits.is_null() {
                let _ = DeleteObject(hbm_color);
                return None;
            }
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());

            let hbm_mask: HBITMAP = CreateBitmap(32, 32, 1, 1, None);
            let ii = ICONINFO {
                fIcon: true.into(),
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: hbm_mask,
                hbmColor: hbm_color,
            };
            let hicon = CreateIconIndirect(&ii).ok();
            let _ = DeleteObject(hbm_color);
            if !hbm_mask.is_invalid() {
                let _ = DeleteObject(hbm_mask);
            }
            hicon
        }
    }

    fn build_prev_icon() -> Option<HICON> {
        let mut buf = [0u8; 32 * 32 * 4];
        fill_rect(&mut buf, 6, 7, 10, 25);
        fill_triangle_left(&mut buf, 11.0, 25.0, 16.0, 9.0);
        create_rgba_icon(&buf)
    }

    fn build_next_icon() -> Option<HICON> {
        let mut buf = [0u8; 32 * 32 * 4];
        fill_triangle_right(&mut buf, 7.0, 21.0, 16.0, 9.0);
        fill_rect(&mut buf, 22, 7, 26, 25);
        create_rgba_icon(&buf)
    }

    fn build_play_icon() -> Option<HICON> {
        let mut buf = [0u8; 32 * 32 * 4];
        fill_triangle_right(&mut buf, 9.0, 25.0, 16.0, 10.0);
        create_rgba_icon(&buf)
    }

    fn build_pause_icon() -> Option<HICON> {
        let mut buf = [0u8; 32 * 32 * 4];
        fill_rect(&mut buf, 8, 6, 13, 26);
        fill_rect(&mut buf, 19, 6, 24, 26);
        create_rgba_icon(&buf)
    }

    fn write_tip(dst: &mut [u16; 260], text: &str) {
        dst.fill(0);
        for (i, ch) in text.encode_utf16().take(259).enumerate() {
            dst[i] = ch;
        }
    }

    fn build_buttons(playing: bool) -> [THUMBBUTTON; 3] {
        let icons = get_icons();
        let mut prev = THUMBBUTTON::default();
        prev.dwMask = THB_ICON | THB_TOOLTIP | THB_FLAGS;
        prev.iId = BTN_PREV;
        prev.hIcon = HICON(icons.prev as *mut _);
        prev.dwFlags = THBF_ENABLED;
        write_tip(&mut prev.szTip, "Предыдущий трек");

        let mut pp = THUMBBUTTON::default();
        pp.dwMask = THB_ICON | THB_TOOLTIP | THB_FLAGS;
        pp.iId = BTN_PLAY_PAUSE;
        pp.hIcon = HICON((if playing { icons.pause } else { icons.play }) as *mut _);
        pp.dwFlags = THBF_ENABLED;
        write_tip(&mut pp.szTip, if playing { "Пауза" } else { "Воспроизвести" });

        let mut next = THUMBBUTTON::default();
        next.dwMask = THB_ICON | THB_TOOLTIP | THB_FLAGS;
        next.iId = BTN_NEXT;
        next.hIcon = HICON(icons.next as *mut _);
        next.dwFlags = THBF_ENABLED;
        write_tip(&mut next.szTip, "Следующий трек");

        [prev, pp, next]
    }

    fn create_taskbar_list() -> Option<ITaskbarList3> {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            if hr.is_err() && hr != RPC_E_CHANGED_MODE {
                return None;
            }
            let tb: ITaskbarList3 =
                CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok()?;
            if tb.HrInit().is_err() {
                return None;
            }
            Some(tb)
        }
    }

    fn add_thumb_buttons(hwnd: HWND) {
        let Some(tb) = create_taskbar_list() else {
            return;
        };
        let buttons = build_buttons(IS_PLAYING.load(Ordering::Relaxed));
        unsafe {
            if tb.ThumbBarAddButtons(hwnd, &buttons).is_ok() {
                BUTTONS_ADDED.store(true, Ordering::Relaxed);
            } else if tb.ThumbBarUpdateButtons(hwnd, &buttons).is_ok() {
                BUTTONS_ADDED.store(true, Ordering::Relaxed);
            }
        }
    }

    fn update_thumb_buttons(hwnd: HWND) {
        if !BUTTONS_ADDED.load(Ordering::Relaxed) {
            add_thumb_buttons(hwnd);
            return;
        }
        let Some(tb) = create_taskbar_list() else {
            return;
        };
        let buttons = build_buttons(IS_PLAYING.load(Ordering::Relaxed));
        unsafe {
            let _ = tb.ThumbBarUpdateButtons(hwnd, &buttons);
        }
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _uid_subclass: usize,
        dw_ref_data: usize,
    ) -> LRESULT {
        let taskbar_created = WM_TASKBAR_CREATED.load(Ordering::Relaxed);

        if msg == WM_COMMAND {
            let hi = ((wparam.0 >> 16) & 0xFFFF) as u32;
            let lo = (wparam.0 & 0xFFFF) as u32;
            if hi == THBN_CLICKED && dw_ref_data != 0 {
                let app = &*(dw_ref_data as *const tauri::AppHandle);
                match lo {
                    BTN_PREV => {
                        let _ = app.emit("hotkey-action", "prev_track");
                        return LRESULT(0);
                    }
                    BTN_PLAY_PAUSE => {
                        let _ = app.emit("hotkey-action", "play_pause");
                        return LRESULT(0);
                    }
                    BTN_NEXT => {
                        let _ = app.emit("hotkey-action", "next_track");
                        return LRESULT(0);
                    }
                    _ => {}
                }
            }
        } else if taskbar_created != 0 && msg == taskbar_created {
            BUTTONS_ADDED.store(false, Ordering::Relaxed);
            add_thumb_buttons(hwnd);
        } else if msg == WM_VOLNA_UPDATE_THUMBBAR {
            update_thumb_buttons(hwnd);
        } else if msg == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
            if dw_ref_data != 0 {
                drop(Box::from_raw(dw_ref_data as *mut tauri::AppHandle));
            }
            MAIN_HWND.store(0, Ordering::Relaxed);
            BUTTONS_ADDED.store(false, Ordering::Relaxed);
        }

        DefSubclassProc(hwnd, msg, wparam, lparam)
    }

    pub fn init(window: &tauri::WebviewWindow) {
        let Ok(hwnd) = window.hwnd() else {
            return;
        };
        let raw = hwnd.0 as isize;
        MAIN_HWND.store(raw, Ordering::Relaxed);

        unsafe {
            let name: Vec<u16> = "TaskbarButtonCreated\0".encode_utf16().collect();
            let msg_id = RegisterWindowMessageW(PCWSTR(name.as_ptr()));
            WM_TASKBAR_CREATED.store(msg_id, Ordering::Relaxed);
        }

        let app_handle = window.app_handle().clone();
        let win_clone = window.clone();
        let _ = win_clone.run_on_main_thread(move || unsafe {
            let hwnd = HWND(raw as *mut _);
            let boxed = Box::into_raw(Box::new(app_handle)) as usize;
            let _ = SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, boxed);
            add_thumb_buttons(hwnd);
        });
    }

    pub fn set_playing(playing: bool) {
        IS_PLAYING.store(playing, Ordering::Relaxed);
        let raw = MAIN_HWND.load(Ordering::Relaxed);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    HWND(raw as *mut _),
                    WM_VOLNA_UPDATE_THUMBBAR,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    pub fn init(_window: &tauri::WebviewWindow) {}
    pub fn set_playing(_playing: bool) {}
}

pub use imp::{init, set_playing};
