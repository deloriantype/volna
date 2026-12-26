#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../src-tauri/src/audius.rs"]
pub mod audius;
#[path = "../../src-tauri/src/cover.rs"]
pub mod cover;
#[path = "../../src-tauri/src/db.rs"]
pub mod db;
#[path = "../../src-tauri/src/discord_rpc.rs"]
pub mod discord_rpc;
#[path = "../../src-tauri/src/dpi_proxy.rs"]
pub mod dpi_proxy;
#[path = "../../src-tauri/src/fckcensor.rs"]
pub mod fckcensor;
#[path = "../../src-tauri/src/matching.rs"]
pub mod matching;
#[path = "../../src-tauri/src/models.rs"]
pub mod models;
#[path = "../../src-tauri/src/slopless.rs"]
pub mod slopless;
#[path = "../../src-tauri/src/soundcloud.rs"]
pub mod soundcloud;
#[path = "../../src-tauri/src/spotify.rs"]
pub mod spotify;
#[path = "../../src-tauri/src/vkmusic.rs"]
pub mod vkmusic;
#[path = "../../src-tauri/src/web_token.rs"]
pub mod web_token;
#[path = "../../src-tauri/src/windivert_dpi.rs"]
pub mod windivert_dpi;
#[path = "../../src-tauri/src/yandex.rs"]
pub mod yandex;
#[path = "../../src-tauri/src/youtube.rs"]
pub mod youtube;
#[path = "../../src-tauri/src/ytmusic.rs"]
pub mod ytmusic;

#[path = "audio_native.rs"]
pub mod audio_native;

pub mod audio {
    pub use crate::audio_native::probe_playable;
}

mod backend;

use backend::{Backend, UiSnapshot, format_dur, format_sec, src_badge, src_color, track_key};
use models::Track;
use gpui::{
    App, AsyncApp, Bounds, Context, ElementId, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ObjectFit, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, WeakEntity, Window, WindowBounds,
    WindowOptions, div, img, prelude::*, px, rgb, rgba, size,
};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewTab {
    Wave,
    Search,
    Community,
    Collection,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AirTheme {
    Adaptive,
    Obsidian,
    Light,
    Cobalt,
    Sakura,
    Emerald,
}

impl AirTheme {
    fn label(self) -> &'static str {
        match self {
            AirTheme::Adaptive => "Адаптивная",
            AirTheme::Obsidian => "Обсидиан",
            AirTheme::Light => "Светлая",
            AirTheme::Cobalt => "Кобальт",
            AirTheme::Sakura => "Сакура",
            AirTheme::Emerald => "Изумруд",
        }
    }

    fn next(self) -> Self {
        match self {
            AirTheme::Adaptive => AirTheme::Obsidian,
            AirTheme::Obsidian => AirTheme::Light,
            AirTheme::Light => AirTheme::Cobalt,
            AirTheme::Cobalt => AirTheme::Sakura,
            AirTheme::Sakura => AirTheme::Emerald,
            AirTheme::Emerald => AirTheme::Adaptive,
        }
    }
}

struct ThemeColors {
    bg: u32,
    sidebar: u32,
    surface: u32,
    surface_hover: u32,
    card: u32,
    border: u32,
    ink: u32,
    muted: u32,
    accent: u32,
    accent_soft: u32,
    player_bg: u32,
    is_light: bool,
}

fn rgb_u32(c: [u8; 3]) -> u32 {
    ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32)
}

fn blend_dark(c: [u8; 3], factor: f32, base: u8) -> u32 {
    let r = (base as f32 + c[0] as f32 * factor).min(255.0) as u32;
    let g = (base as f32 + c[1] as f32 * factor).min(255.0) as u32;
    let b = (base as f32 + c[2] as f32 * factor).min(255.0) as u32;
    (r << 16) | (g << 8) | b
}

fn theme_palette(theme: AirTheme, accent_a: [u8; 3]) -> ThemeColors {
    match theme {
        AirTheme::Adaptive => {
            let acc = rgb_u32(accent_a);
            ThemeColors {
                bg: blend_dark(accent_a, 0.14, 8),
                sidebar: blend_dark(accent_a, 0.10, 10),
                surface: blend_dark(accent_a, 0.18, 16),
                surface_hover: blend_dark(accent_a, 0.25, 24),
                card: blend_dark(accent_a, 0.16, 13),
                border: 0xffffff1c,
                ink: 0xf7f7fa,
                muted: 0xa0a4b8,
                accent: acc,
                accent_soft: (acc << 8) | 0x36,
                player_bg: blend_dark(accent_a, 0.14, 11),
                is_light: false,
            }
        }
        AirTheme::Obsidian => ThemeColors {
            bg: 0x030304,
            sidebar: 0x09090d,
            surface: 0x121218,
            surface_hover: 0x1a1a22,
            card: 0x0e0e14,
            border: 0xffffff17,
            ink: 0xf7f7fa,
            muted: 0x94949e,
            accent: 0x6c86ff,
            accent_soft: 0x6c86ff2e,
            player_bg: 0x0d0d13,
            is_light: false,
        },
        AirTheme::Light => ThemeColors {
            bg: 0xf6f5f4,
            sidebar: 0xebeaec,
            surface: 0xffffff,
            surface_hover: 0xe6e7ef,
            card: 0xffffff,
            border: 0x1717281f,
            ink: 0x131316,
            muted: 0x69696f,
            accent: 0x162cff,
            accent_soft: 0x162cff1f,
            player_bg: 0xffffff,
            is_light: true,
        },
        AirTheme::Cobalt => ThemeColors {
            bg: 0x050814,
            sidebar: 0x080d1e,
            surface: 0x0e152e,
            surface_hover: 0x152042,
            card: 0x0a1024,
            border: 0x82a5ff29,
            ink: 0xf4f7ff,
            muted: 0x8ea0c8,
            accent: 0x4d7dff,
            accent_soft: 0x4d7dff33,
            player_bg: 0x090f22,
            is_light: false,
        },
        AirTheme::Sakura => ThemeColors {
            bg: 0x0b060d,
            sidebar: 0x110914,
            surface: 0x1b1020,
            surface_hover: 0x26162e,
            card: 0x140c18,
            border: 0xff96d226,
            ink: 0xfdf5fb,
            muted: 0xb898b0,
            accent: 0xec4899,
            accent_soft: 0xec489933,
            player_bg: 0x120a16,
            is_light: false,
        },
        AirTheme::Emerald => ThemeColors {
            bg: 0x040c09,
            sidebar: 0x07120d,
            surface: 0x0e2119,
            surface_hover: 0x142d23,
            card: 0x091712,
            border: 0x34d39929,
            ink: 0xf2fbf7,
            muted: 0x86b39f,
            accent: 0x10b981,
            accent_soft: 0x10b98133,
            player_bg: 0x08150f,
            is_light: false,
        },
    }
}

struct VolnaApp {
    backend: Arc<Backend>,
    snap: UiSnapshot,
    tab: ViewTab,
    collection_sub: &'static str,
    theme: AirTheme,
    mood_idx: usize,
    queue_open: bool,
    search_input: String,
    search_focused: bool,
    muted: bool,
    prev_vol: f32,
    focus_handle: FocusHandle,
}

impl Focusable for VolnaApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl VolnaApp {
    fn new(backend: Arc<Backend>, cx: &mut Context<Self>) -> Self {
        let snap = backend.snap.lock().unwrap().clone();

        cx.spawn(async move |this: WeakEntity<VolnaApp>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(240))
                    .await;
                let mut should_notify = false;
                if let Some(app) = this.upgrade() {
                    let _ = app.update(cx, |state, cx| {
                        let audio_changed = state.backend.poll_audio_tick();
                        let new_rev = state.backend.snap.lock().unwrap().revision;
                        if audio_changed || new_rev != state.snap.revision {
                            state.snap = state.backend.snap.lock().unwrap().clone();
                            should_notify = true;
                        }
                        if should_notify {
                            cx.notify();
                        }
                    });
                } else {
                    break;
                }
            }
        })
        .detach();

        Self {
            backend,
            snap,
            tab: ViewTab::Wave,
            collection_sub: "yandex",
            theme: AirTheme::Adaptive,
            mood_idx: 0,
            queue_open: false,
            search_input: String::new(),
            search_focused: false,
            muted: false,
            prev_vol: 0.8,
            focus_handle: cx.focus_handle(),
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if self.search_focused {
            match key {
                "backspace" => {
                    self.search_input.pop();
                    cx.notify();
                }
                "enter" => {
                    if !self.search_input.trim().is_empty() {
                        self.tab = ViewTab::Search;
                        self.backend.search(self.search_input.clone());
                        cx.notify();
                    }
                }
                "escape" => {
                    self.search_focused = false;
                    cx.notify();
                }
                _ => {
                    if let Some(ch) = &event.keystroke.key_char {
                        if !ch.chars().any(|c| c.is_control()) {
                            self.search_input.push_str(ch);
                            cx.notify();
                        }
                    } else if key.len() == 1 && !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                        self.search_input.push_str(key);
                        cx.notify();
                    }
                }
            }
            return;
        }

        if key == "space" {
            self.backend.toggle_play();
            cx.notify();
        }
    }

    fn cover_box(
        &self,
        url: Option<&str>,
        size_px: f32,
        radius_px: f32,
        fallback_col: u32,
        p: &ThemeColors,
    ) -> impl IntoElement {
        let cached = url
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .and_then(|u| self.snap.covers.get(u))
            .cloned();

        let base = div()
            .w(px(size_px))
            .h(px(size_px))
            .rounded(px(radius_px))
            .overflow_hidden()
            .flex_shrink_0()
            .bg(rgb(fallback_col))
            .border_1()
            .border_color(rgba(p.border));

        if let Some(rimg) = cached {
            base.child(
                img(rimg)
                    .w(px(size_px))
                    .h(px(size_px))
                    .object_fit(ObjectFit::Cover),
            )
        } else {
            base
        }
    }

    fn render_track_row(
        &self,
        idx: usize,
        t: &Track,
        list_clone: &[Track],
        prefix: &str,
        p: &ThemeColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_cur = self
            .snap
            .current_track
            .as_ref()
            .map(|ct| ct.id == t.id && ct.source == t.source)
            .unwrap_or(false);
        let artist = t
            .artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let dur = format_dur(t.duration_ms);
        let badge = src_badge(&t.source);
        let bcol = src_color(&t.source);
        let list_for_click = list_clone.to_vec();
        let backend_c = self.backend.clone();
        let is_liked = self.snap.liked_keys.contains(&track_key(t));
        let track_for_like = t.clone();
        let backend_like = self.backend.clone();

        div()
            .id(ElementId::Name(SharedString::from(format!("{prefix}-{idx}"))))
            .px(px(12.0))
            .py(px(8.0))
            .rounded(px(12.0))
            .bg(if is_cur { rgba(p.accent_soft) } else { rgba(0x00000000) })
            .border_1()
            .border_color(if is_cur { rgba(p.border) } else { rgba(0x00000000) })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(p.surface_hover)))
            .on_click(cx.listener(move |this, _, _, cx| {
                backend_c.play_from_list(list_for_click.clone(), idx);
                this.snap = backend_c.snap.lock().unwrap().clone();
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .w(px(22.0))
                            .text_size(px(12.0))
                            .text_color(if is_cur { rgb(p.accent) } else { rgb(p.muted) })
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(if is_cur { "▶".to_string() } else { format!("{}", idx + 1) }),
                    )
                    .child(self.cover_box(t.cover_url.as_deref(), 40.0, 8.0, bcol, p))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if is_cur { rgb(p.accent) } else { rgb(p.ink) })
                                    .truncate()
                                    .child(t.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(p.muted))
                                    .truncate()
                                    .child(artist),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .flex_shrink_0()
                    .child(
                        div()
                            .id(ElementId::Name(SharedString::from(format!("{prefix}-lk-{idx}"))))
                            .px(px(6.0))
                            .py(px(3.0))
                            .rounded(px(6.0))
                            .text_size(px(12.0))
                            .text_color(if is_liked { rgb(0xef4444) } else { rgb(p.muted) })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                backend_like.toggle_like(track_for_like.clone());
                                this.snap = backend_like.snap.lock().unwrap().clone();
                                cx.notify();
                            }))
                            .child(if is_liked { "♥" } else { "♡" }),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .bg(rgb(bcol))
                            .text_color(rgb(0x0b0c10))
                            .text_size(px(10.0))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(badge),
                    )
                    .child(
                        div()
                            .w(px(38.0))
                            .text_size(px(12.0))
                            .text_color(rgb(p.muted))
                            .child(dur),
                    ),
            )
    }
}

impl Render for VolnaApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme_palette(self.theme, self.snap.accent_a);
        let moods = [
            ("default", "Моя волна"),
            ("energetic", "Бодрая"),
            ("calm", "Спокойная"),
            ("happy", "Весёлая"),
            ("sad", "Грустная"),
        ];

        let cur_track = self.snap.current_track.clone();
        let cur_title = cur_track
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "Включи волну или трек".to_string());
        let cur_artist = cur_track
            .as_ref()
            .map(|t| t.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "))
            .unwrap_or_else(|| "Volna".to_string());
        let cur_badge = cur_track.as_ref().map(|t| src_badge(&t.source)).unwrap_or("—");
        let cur_bcol = cur_track.as_ref().map(|t| src_color(&t.source)).unwrap_or(p.accent);
        let cur_liked = cur_track
            .as_ref()
            .map(|t| self.snap.liked_keys.contains(&track_key(t)))
            .unwrap_or(false);

        let prog_frac = if self.snap.dur_secs > 0.0 {
            (self.snap.pos_secs / self.snap.dur_secs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let vol_pct = if self.muted { 0 } else { (self.snap.volume * 100.0).round() as u32 };

        let wave_pool: Vec<_> = if !self.snap.wave_tracks.is_empty() {
            self.snap.wave_tracks.clone()
        } else {
            self.snap.chart_tracks.clone()
        };

        let user_label = self
            .snap
            .ym_name
            .clone()
            .or_else(|| self.snap.sp_name.clone())
            .or_else(|| self.snap.sc_name.clone())
            .unwrap_or_else(|| "Гость".to_string());

        div()
            .size_full()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .flex()
            .flex_col()
            .bg(rgb(p.bg))
            .text_color(rgb(p.ink))
            // Main workspace row (Sidebar + Content + Optional Queue Drawer)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    // Left Sidebar (1-to-1 with Sidebar.svelte)
                    .child(
                        div()
                            .w(px(236.0))
                            .h_full()
                            .bg(rgb(p.sidebar))
                            .border_r_1()
                            .border_color(rgba(p.border))
                            .p(px(14.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            // Brand logo
                            .child(
                                div()
                                    .id("brand-home")
                                    .h(px(44.0))
                                    .px(px(8.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.tab = ViewTab::Wave;
                                        cx.notify();
                                    }))
                                    .child(if let Some(wm) = self.backend.wordmark.clone() {
                                        div().child(
                                            img(wm)
                                                .h(px(28.0))
                                                .w(px(110.0))
                                                .object_fit(ObjectFit::Contain),
                                        )
                                    } else {
                                        div()
                                            .text_size(px(20.0))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child("Volna")
                                    })
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .rounded(px(6.0))
                                            .bg(rgba(p.accent_soft))
                                            .text_color(rgb(p.accent))
                                            .text_size(px(9.5))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child("GPUI"),
                                    ),
                            )
                            // Primary nav (Поиск, Главная, Сообщество, Коллекция)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .children([
                                        (ViewTab::Search, "Поиск"),
                                        (ViewTab::Wave, "Главная"),
                                        (ViewTab::Community, "Сообщество"),
                                        (ViewTab::Collection, "Коллекция"),
                                    ].into_iter().map(|(t, label)| {
                                        let active = self.tab == t;
                                        div()
                                            .id(ElementId::Name(SharedString::from(format!("nav-{label}"))))
                                            .px(px(12.0))
                                            .py(px(9.0))
                                            .rounded(px(11.0))
                                            .cursor_pointer()
                                            .bg(if active { rgba(p.accent_soft) } else { rgba(0x00000000) })
                                            .text_color(if active { rgb(p.accent) } else { rgb(p.muted) })
                                            .font_weight(if active { gpui::FontWeight::BOLD } else { gpui::FontWeight::MEDIUM })
                                            .text_size(px(13.5))
                                            .hover(|s| s.bg(rgb(p.surface_hover)))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.tab = t;
                                                if t == ViewTab::Collection && this.snap.collection_tracks.is_empty() {
                                                    this.backend.load_collection(this.collection_sub);
                                                }
                                                cx.notify();
                                            }))
                                            .child(label)
                                    })),
                            )
                            .child(div().h(px(1.0)).w_full().bg(rgba(p.border)))
                            // Моя полка
                            .child(
                                div()
                                    .id("sidebar-shelf")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .px(px(8.0))
                                            .pb(px(4.0))
                                            .text_size(px(10.5))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(p.muted))
                                            .child("МОЯ ПОЛКА"),
                                    )
                                    .when(self.snap.has_ym, |el| {
                                        el.child(
                                            div()
                                                .id("shelf-ym")
                                                .px(px(10.0))
                                                .py(px(7.0))
                                                .rounded(px(10.0))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgb(p.surface_hover)))
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.tab = ViewTab::Collection;
                                                    this.collection_sub = "yandex";
                                                    this.backend.load_collection("yandex");
                                                    cx.notify();
                                                }))
                                                .child(div().w(px(8.0)).h(px(8.0)).rounded(px(4.0)).bg(rgb(0xffcc00)))
                                                .child(div().text_size(px(12.5)).child("Мне нравится · ЯМ")),
                                        )
                                    })
                                    .when(self.snap.has_sp, |el| {
                                        el.child(
                                            div()
                                                .id("shelf-sp")
                                                .px(px(10.0))
                                                .py(px(7.0))
                                                .rounded(px(10.0))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgb(p.surface_hover)))
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.tab = ViewTab::Collection;
                                                    this.collection_sub = "spotify";
                                                    this.backend.load_collection("spotify");
                                                    cx.notify();
                                                }))
                                                .child(div().w(px(8.0)).h(px(8.0)).rounded(px(4.0)).bg(rgb(0x1ed760)))
                                                .child(div().text_size(px(12.5)).child("Мне нравится · SP")),
                                        )
                                    })
                                    .when(self.snap.has_sc, |el| {
                                        el.child(
                                            div()
                                                .id("shelf-sc")
                                                .px(px(10.0))
                                                .py(px(7.0))
                                                .rounded(px(10.0))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgb(p.surface_hover)))
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.tab = ViewTab::Collection;
                                                    this.collection_sub = "soundcloud";
                                                    this.backend.load_collection("soundcloud");
                                                    cx.notify();
                                                }))
                                                .child(div().w(px(8.0)).h(px(8.0)).rounded(px(4.0)).bg(rgb(0xff6a2a)))
                                                .child(div().text_size(px(12.5)).child("Мне нравится · SC")),
                                        )
                                    })
                                    .children(self.snap.playlists.iter().take(12).enumerate().map(|(i, pl)| {
                                        div()
                                            .id(ElementId::Name(SharedString::from(format!("sb-pl-{i}"))))
                                            .px(px(10.0))
                                            .py(px(6.0))
                                            .rounded(px(9.0))
                                            .text_size(px(12.0))
                                            .text_color(rgb(p.muted))
                                            .truncate()
                                            .child(pl.title.clone())
                                    })),
                            )
                            // Bottom Settings button
                            .child(
                                div()
                                    .id("nav-settings")
                                    .px(px(12.0))
                                    .py(px(9.0))
                                    .rounded(px(11.0))
                                    .cursor_pointer()
                                    .bg(if self.tab == ViewTab::Settings { rgba(p.accent_soft) } else { rgb(p.surface) })
                                    .border_1()
                                    .border_color(rgba(p.border))
                                    .text_color(if self.tab == ViewTab::Settings { rgb(p.accent) } else { rgb(p.ink) })
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .hover(|s| s.bg(rgb(p.surface_hover)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.tab = ViewTab::Settings;
                                        cx.notify();
                                    }))
                                    .child("⚙ Настройки"),
                            ),
                    )
                    // Center column (Topbar + Scrollable View)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            // Topbar (56px)
                            .child(
                                div()
                                    .h(px(56.0))
                                    .w_full()
                                    .px(px(22.0))
                                    .border_b_1()
                                    .border_color(rgba(p.border))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(14.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .flex_1()
                                            .child(
                                                div()
                                                    .id("top-refresh")
                                                    .w(px(32.0))
                                                    .h(px(32.0))
                                                    .rounded(px(16.0))
                                                    .bg(rgb(p.surface))
                                                    .border_1()
                                                    .border_color(rgba(p.border))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.backend.load_wave(moods[this.mood_idx].0);
                                                        cx.notify();
                                                    }))
                                                    .child("⟳"),
                                            )
                                            // Search input pill
                                            .child(
                                                div()
                                                    .id("top-search-box")
                                                    .w(px(360.0))
                                                    .h(px(36.0))
                                                    .px(px(14.0))
                                                    .rounded(px(18.0))
                                                    .bg(rgb(p.surface))
                                                    .border_1()
                                                    .border_color(if self.search_focused { rgb(p.accent) } else { rgba(p.border) })
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .cursor_text()
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.search_focused = true;
                                                        this.focus_handle.focus(window, cx);
                                                        cx.notify();
                                                    }))
                                                    .child(
                                                        div()
                                                            .text_size(px(13.0))
                                                            .text_color(if self.search_input.is_empty() { rgb(p.muted) } else { rgb(p.ink) })
                                                            .child(if self.search_input.is_empty() {
                                                                "Поиск трека, артиста, альбома...".to_string()
                                                            } else {
                                                                format!("{}{}", self.search_input, if self.search_focused { "|" } else { "" })
                                                            }),
                                                    )
                                                    .when(!self.search_input.is_empty(), |el| {
                                                        el.child(
                                                            div()
                                                                .id("search-go")
                                                                .px(px(8.0))
                                                                .py(px(2.0))
                                                                .rounded(px(8.0))
                                                                .bg(rgb(p.accent))
                                                                .text_color(rgb(0xffffff))
                                                                .text_size(px(11.0))
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .cursor_pointer()
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.tab = ViewTab::Search;
                                                                    this.backend.search(this.search_input.clone());
                                                                    cx.notify();
                                                                }))
                                                                .child("Найти"),
                                                        )
                                                    }),
                                            ),
                                    )
                                    // Right topbar pills
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .when(!self.snap.status_msg.is_empty(), |el| {
                                                el.child(
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(4.0))
                                                        .rounded(px(99.0))
                                                        .bg(rgba(p.accent_soft))
                                                        .text_color(rgb(p.accent))
                                                        .text_size(px(11.5))
                                                        .child(self.snap.status_msg.clone()),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .id("top-theme")
                                                    .px(px(11.0))
                                                    .py(px(6.0))
                                                    .rounded(px(99.0))
                                                    .bg(rgb(p.surface))
                                                    .border_1()
                                                    .border_color(rgba(p.border))
                                                    .text_size(px(12.0))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.theme = this.theme.next();
                                                        cx.notify();
                                                    }))
                                                    .child(format!("Тема: {}", self.theme.label())),
                                            )
                                            .child(
                                                div()
                                                    .px(px(11.0))
                                                    .py(px(6.0))
                                                    .rounded(px(99.0))
                                                    .bg(rgb(p.surface))
                                                    .border_1()
                                                    .border_color(rgba(p.border))
                                                    .text_size(px(12.0))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .child(user_label),
                                            ),
                                    ),
                            )
                            // Main Scrollable View Area
                            .child(
                                div()
                                    .id("main-scroll")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .p(px(22.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(20.0))
                                    // WAVE VIEW
                                    .when(self.tab == ViewTab::Wave, |el| {
                                        let cover_pool: Vec<_> = wave_pool
                                            .iter()
                                            .filter(|t| t.cover_url.is_some())
                                            .take(5)
                                            .cloned()
                                            .collect();
                                        let center_cov = cur_track
                                            .as_ref()
                                            .and_then(|t| t.cover_url.as_deref())
                                            .or_else(|| cover_pool.first().and_then(|t| t.cover_url.as_deref()));

                                        el.child(
                                            // Hero Моя волна card
                                            div()
                                                .w_full()
                                                .p(px(22.0))
                                                .rounded(px(22.0))
                                                .bg(rgb(p.card))
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap(px(16.0))
                                                // 5-cover fanned showcase
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .gap(px(12.0))
                                                        .children([1usize, 2usize].into_iter().rev().map(|i| {
                                                            let u = cover_pool.get(i).and_then(|t| t.cover_url.as_deref());
                                                            self.cover_box(u, 82.0, 14.0, p.surface_hover, &p)
                                                        }))
                                                        .child(
                                                            div()
                                                                .id("hero-center-play")
                                                                .relative()
                                                                .w(px(148.0))
                                                                .h(px(148.0))
                                                                .rounded(px(20.0))
                                                                .overflow_hidden()
                                                                .border_2()
                                                                .border_color(rgb(p.accent))
                                                                .cursor_pointer()
                                                                .on_click(cx.listener({
                                                                    let wp = wave_pool.clone();
                                                                    move |this, _, _, cx| {
                                                                        if this.snap.current_track.is_some() {
                                                                            this.backend.toggle_play();
                                                                        } else if !wp.is_empty() {
                                                                            this.backend.play_from_list(wp.clone(), 0);
                                                                        }
                                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                                        cx.notify();
                                                                    }
                                                                }))
                                                                .child(self.cover_box(center_cov, 148.0, 18.0, p.accent, &p))
                                                                .child(
                                                                    div()
                                                                        .absolute()
                                                                        .inset_0()
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .child(
                                                                            div()
                                                                                .w(px(46.0))
                                                                                .h(px(46.0))
                                                                                .rounded(px(23.0))
                                                                                .bg(rgba(0x000000aa))
                                                                                .text_color(rgb(0xffffff))
                                                                                .flex()
                                                                                .items_center()
                                                                                .justify_center()
                                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                                .child(if self.snap.is_playing { "II" } else { "▶" }),
                                                                        ),
                                                                ),
                                                        )
                                                        .children([3usize, 4usize].into_iter().map(|i| {
                                                            let u = cover_pool.get(i).and_then(|t| t.cover_url.as_deref());
                                                            self.cover_box(u, 82.0, 14.0, p.surface_hover, &p)
                                                        })),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .items_center()
                                                        .gap(px(3.0))
                                                        .child(
                                                            div()
                                                                .text_size(px(24.0))
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .child("Моя волна"),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(13.0))
                                                                .text_color(rgb(p.muted))
                                                                .child(if self.snap.loading_wave {
                                                                    "Подбираем треки...".to_string()
                                                                } else {
                                                                    format!("{cur_title} — {cur_artist}")
                                                                }),
                                                        ),
                                                )
                                                // Mood pills
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .justify_center()
                                                        .gap(px(8.0))
                                                        .children(moods.iter().enumerate().map(|(idx, (id, label))| {
                                                            let active = self.mood_idx == idx;
                                                            let mood_id = *id;
                                                            div()
                                                                .id(ElementId::Name(SharedString::from(format!("mood-{idx}"))))
                                                                .px(px(13.0))
                                                                .py(px(6.0))
                                                                .rounded(px(99.0))
                                                                .cursor_pointer()
                                                                .bg(if active { rgb(p.accent) } else { rgb(p.surface) })
                                                                .border_1()
                                                                .border_color(rgba(p.border))
                                                                .text_color(if active { rgb(0xffffff) } else { rgb(p.ink) })
                                                                .text_size(px(12.0))
                                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.mood_idx = idx;
                                                                    this.backend.load_wave(mood_id);
                                                                    cx.notify();
                                                                }))
                                                                .child(*label)
                                                        })),
                                                ),
                                        )
                                        // Недавно слушали
                                        .when(!self.snap.recent_tracks.is_empty(), |el| {
                                            let rec = self.snap.recent_tracks.clone();
                                            el.child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(10.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(15.0))
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .child("Недавно слушали"),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .gap(px(10.0))
                                                            .overflow_hidden()
                                                            .children(rec.iter().take(7).enumerate().map(|(idx, t)| {
                                                                let r_list = rec.clone();
                                                                div()
                                                                    .id(ElementId::Name(SharedString::from(format!("rec-{idx}"))))
                                                                    .w(px(118.0))
                                                                    .p(px(8.0))
                                                                    .rounded(px(12.0))
                                                                    .bg(rgb(p.card))
                                                                    .border_1()
                                                                    .border_color(rgba(p.border))
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap(px(6.0))
                                                                    .cursor_pointer()
                                                                    .hover(|s| s.bg(rgb(p.surface_hover)))
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.backend.play_from_list(r_list.clone(), idx);
                                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                                        cx.notify();
                                                                    }))
                                                                    .child(self.cover_box(t.cover_url.as_deref(), 100.0, 9.0, src_color(&t.source), &p))
                                                                    .child(
                                                                        div()
                                                                            .text_size(px(12.0))
                                                                            .font_weight(gpui::FontWeight::BOLD)
                                                                            .truncate()
                                                                            .child(t.title.clone()),
                                                                    )
                                                            })),
                                                    ),
                                            )
                                        })
                                        // Очередь волны / Топ треки
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .text_size(px(15.0))
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .child("Треки волны"),
                                                )
                                                .children(
                                                    wave_pool
                                                        .iter()
                                                        .take(25)
                                                        .enumerate()
                                                        .map(|(idx, t)| self.render_track_row(idx, t, &wave_pool, "wv", &p, cx)),
                                                ),
                                        )
                                    })
                                    // SEARCH VIEW
                                    .when(self.tab == ViewTab::Search, |el| {
                                        let srch = self.snap.search_tracks.clone();
                                        el.child(
                                            div()
                                                .text_size(px(20.0))
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .child(if self.snap.search_loading {
                                                    format!("Ищем «{}»...", self.snap.search_query)
                                                } else if srch.is_empty() {
                                                    "Введите запрос в поиск сверху и нажмите Enter".to_string()
                                                } else {
                                                    format!("Результаты по «{}» ({})", self.snap.search_query, srch.len())
                                                }),
                                        )
                                        .children(
                                            srch.iter()
                                                .enumerate()
                                                .map(|(idx, t)| self.render_track_row(idx, t, &srch, "sr", &p, cx)),
                                        )
                                    })
                                    // COLLECTION VIEW
                                    .when(self.tab == ViewTab::Collection, |el| {
                                        let col = self.snap.collection_tracks.clone();
                                        el.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_size(px(22.0))
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .child("Моя коллекция"),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .gap(px(8.0))
                                                        .children([
                                                            ("yandex", "Яндекс"),
                                                            ("spotify", "Spotify"),
                                                            ("soundcloud", "SoundCloud"),
                                                        ].into_iter().map(|(id, name)| {
                                                            let active = self.collection_sub == id;
                                                            div()
                                                                .id(ElementId::Name(SharedString::from(format!("col-{id}"))))
                                                                .px(px(12.0))
                                                                .py(px(6.0))
                                                                .rounded(px(99.0))
                                                                .cursor_pointer()
                                                                .bg(if active { rgb(p.accent) } else { rgb(p.surface) })
                                                                .text_color(if active { rgb(0xffffff) } else { rgb(p.ink) })
                                                                .text_size(px(12.0))
                                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.collection_sub = id;
                                                                    this.backend.load_collection(id);
                                                                    cx.notify();
                                                                }))
                                                                .child(name)
                                                        })),
                                                ),
                                        )
                                        .when(self.snap.collection_loading, |el2| {
                                            el2.child(div().text_color(rgb(p.muted)).child("Загружаем треки..."))
                                        })
                                        .children(
                                            col.iter()
                                                .take(40)
                                                .enumerate()
                                                .map(|(idx, t)| self.render_track_row(idx, t, &col, "cl", &p, cx)),
                                        )
                                    })
                                    // COMMUNITY VIEW
                                    .when(self.tab == ViewTab::Community, |el| {
                                        el.child(
                                            div()
                                                .p(px(20.0))
                                                .rounded(px(16.0))
                                                .bg(rgb(p.card))
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .flex()
                                                .flex_col()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .text_size(px(20.0))
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .child("Сообщество и Volna Jam"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(13.0))
                                                        .text_color(rgb(p.muted))
                                                        .child("Подключение к облачным комнатам, друзьям и чатам в GPUI-клиенте будет добавлено следующим этапом после подтверждения замеров производительности."),
                                                ),
                                        )
                                    })
                                    // SETTINGS VIEW
                                    .when(self.tab == ViewTab::Settings, |el| {
                                        el.child(
                                            div()
                                                .text_size(px(22.0))
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .child("Настройки и подключения (volna.db)"),
                                        )
                                        .child(
                                            div()
                                                .p(px(16.0))
                                                .rounded(px(14.0))
                                                .bg(rgb(p.card))
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(3.0))
                                                        .child(div().font_weight(gpui::FontWeight::BOLD).child("Скин / Тема оформления"))
                                                        .child(div().text_size(px(12.0)).text_color(rgb(p.muted)).child(self.theme.label())),
                                                )
                                                .child(
                                                    div()
                                                        .id("set-theme")
                                                        .px(px(14.0))
                                                        .py(px(8.0))
                                                        .rounded(px(10.0))
                                                        .bg(rgb(p.accent))
                                                        .text_color(rgb(0xffffff))
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_size(px(12.5))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.theme = this.theme.next();
                                                            cx.notify();
                                                        }))
                                                        .child("Переключить"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .p(px(16.0))
                                                .rounded(px(14.0))
                                                .bg(rgb(p.card))
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .flex()
                                                .flex_col()
                                                .gap(px(6.0))
                                                .child(div().font_weight(gpui::FontWeight::BOLD).child("Статус аккаунтов из вашей базы данных"))
                                                .child(div().text_size(px(12.5)).text_color(rgb(p.muted)).child(format!(
                                                    "Яндекс: {} • Spotify: {} • SoundCloud: {} • DPI Proxy: {}",
                                                    self.snap.ym_name.as_deref().unwrap_or(if self.snap.has_ym { "токен найден" } else { "не подключён" }),
                                                    self.snap.sp_name.as_deref().unwrap_or(if self.snap.has_sp { "токен найден" } else { "не подключён" }),
                                                    self.snap.sc_name.as_deref().unwrap_or(if self.snap.has_sc { "токен найден" } else { "не подключён" }),
                                                    if self.snap.dpi_running { "активен" } else { "выкл" }
                                                ))),
                                        )
                                    }),
                            ),
                    )
                    // Optional Right Queue Drawer
                    .when(self.queue_open, |el| {
                        let q = self.snap.current_queue.clone();
                        el.child(
                            div()
                                .w(px(300.0))
                                .h_full()
                                .bg(rgb(p.sidebar))
                                .border_l_1()
                                .border_color(rgba(p.border))
                                .p(px(14.0))
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().font_weight(gpui::FontWeight::BOLD).child(format!("Очередь ({})", q.len())))
                                        .child(
                                            div()
                                                .id("q-close")
                                                .px(px(8.0))
                                                .py(px(3.0))
                                                .rounded(px(6.0))
                                                .bg(rgb(p.surface))
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.queue_open = false;
                                                    cx.notify();
                                                }))
                                                .child("✕"),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("queue-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .children(
                                            q.iter()
                                                .take(40)
                                                .enumerate()
                                                .map(|(idx, t)| self.render_track_row(idx, t, &q, "qd", &p, cx)),
                                        ),
                                ),
                        )
                    }),
            )
            // Floating Bottom PlayerBar (84px)
            .child(
                div()
                    .h(px(84.0))
                    .w_full()
                    .px(px(12.0))
                    .pb(px(10.0))
                    .child(
                        div()
                            .size_full()
                            .rounded(px(18.0))
                            .bg(rgb(p.player_bg))
                            .border_1()
                            .border_color(rgba(p.border))
                            .px(px(16.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.0))
                            // Left: Cover + Track Info + Badges
                            .child(
                                div()
                                    .w(px(290.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(self.cover_box(
                                        cur_track.as_ref().and_then(|t| t.cover_url.as_deref()),
                                        50.0,
                                        10.0,
                                        cur_bcol,
                                        &p,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w_0()
                                            .flex_1()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(13.5))
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .truncate()
                                                            .child(cur_title),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(5.0))
                                                            .py(px(1.0))
                                                            .rounded(px(4.0))
                                                            .bg(rgb(cur_bcol))
                                                            .text_color(rgb(0x0b0c10))
                                                            .text_size(px(9.5))
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .child(cur_badge),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(rgb(p.muted))
                                                    .truncate()
                                                    .child(cur_artist),
                                            ),
                                    ),
                            )
                            // Center: Controls + Progress bar
                            .child(
                                div()
                                    .flex_1()
                                    .max_w(px(520.0))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .child(
                                                div()
                                                    .id("pb-like")
                                                    .px(px(9.0))
                                                    .py(px(5.0))
                                                    .rounded(px(8.0))
                                                    .cursor_pointer()
                                                    .text_color(if cur_liked { rgb(0xef4444) } else { rgb(p.muted) })
                                                    .text_size(px(14.0))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if let Some(t) = this.snap.current_track.clone() {
                                                            this.backend.toggle_like(t);
                                                            this.snap = this.backend.snap.lock().unwrap().clone();
                                                            cx.notify();
                                                        }
                                                    }))
                                                    .child(if cur_liked { "♥" } else { "♡" }),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-shuffle")
                                                    .px(px(8.0))
                                                    .py(px(4.0))
                                                    .rounded(px(8.0))
                                                    .cursor_pointer()
                                                    .text_color(if self.snap.shuffle { rgb(p.accent) } else { rgb(p.muted) })
                                                    .text_size(px(12.5))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.backend.update_snap(|sn| sn.shuffle = !sn.shuffle);
                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                        cx.notify();
                                                    }))
                                                    .child("⇄"),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-prev")
                                                    .px(px(10.0))
                                                    .py(px(5.0))
                                                    .rounded(px(8.0))
                                                    .cursor_pointer()
                                                    .bg(rgb(p.surface))
                                                    .text_size(px(12.5))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.backend.prev();
                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                        cx.notify();
                                                    }))
                                                    .child("⏮"),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-play")
                                                    .w(px(38.0))
                                                    .h(px(38.0))
                                                    .rounded(px(19.0))
                                                    .bg(rgb(p.accent))
                                                    .text_color(rgb(0xffffff))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.backend.toggle_play();
                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                        cx.notify();
                                                    }))
                                                    .child(if self.snap.is_playing { "II" } else { "▶" }),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-next")
                                                    .px(px(10.0))
                                                    .py(px(5.0))
                                                    .rounded(px(8.0))
                                                    .cursor_pointer()
                                                    .bg(rgb(p.surface))
                                                    .text_size(px(12.5))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.backend.next();
                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                        cx.notify();
                                                    }))
                                                    .child("⏭"),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-dislike")
                                                    .px(px(9.0))
                                                    .py(px(5.0))
                                                    .rounded(px(8.0))
                                                    .cursor_pointer()
                                                    .text_color(rgb(p.muted))
                                                    .text_size(px(12.5))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.backend.next();
                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                        cx.notify();
                                                    }))
                                                    .child("👎"),
                                            ),
                                    )
                                    // Progress bar row
                                    .child(
                                        div()
                                            .w_full()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .w(px(36.0))
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(p.muted))
                                                    .child(format_sec(self.snap.pos_secs)),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-prog")
                                                    .flex_1()
                                                    .h(px(6.0))
                                                    .rounded(px(3.0))
                                                    .bg(rgb(p.surface))
                                                    .overflow_hidden()
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(|this, ev: &MouseDownEvent, _w, cx| {
                                                            // Approximate click fraction across 420px bar
                                                            let x = f32::from(ev.position.x);
                                                            let frac = ((x - 450.0) / 420.0).clamp(0.0, 1.0) as f64;
                                                            this.backend.seek_fraction(frac);
                                                            this.snap = this.backend.snap.lock().unwrap().clone();
                                                            cx.notify();
                                                        }),
                                                    )
                                                    .child(
                                                        div()
                                                            .h_full()
                                                            .w(px((420.0 * prog_frac as f32).max(0.0)))
                                                            .bg(rgb(p.accent)),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .w(px(36.0))
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(p.muted))
                                                    .child(format_sec(self.snap.dur_secs)),
                                            ),
                                    ),
                            )
                            // Right: Queue + Volume
                            .child(
                                div()
                                    .w(px(230.0))
                                    .flex()
                                    .items_center()
                                    .justify_end()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .id("pb-queue")
                                            .px(px(9.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(if self.queue_open { rgba(p.accent_soft) } else { rgb(p.surface) })
                                            .text_color(if self.queue_open { rgb(p.accent) } else { rgb(p.ink) })
                                            .text_size(px(12.0))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.queue_open = !this.queue_open;
                                                cx.notify();
                                            }))
                                            .child("☰"),
                                    )
                                    .child(
                                        div()
                                            .id("pb-mute")
                                            .px(px(8.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(rgb(p.surface))
                                            .text_size(px(12.0))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.muted = !this.muted;
                                                if this.muted {
                                                    this.prev_vol = this.snap.volume.max(0.1);
                                                    this.backend.set_volume(0.0);
                                                } else {
                                                    this.backend.set_volume(this.prev_vol);
                                                }
                                                this.snap = this.backend.snap.lock().unwrap().clone();
                                                cx.notify();
                                            }))
                                            .child(if self.muted { "🔇" } else { "🔊" }),
                                    )
                                    .child(
                                        div()
                                            .id("pb-vdown")
                                            .px(px(7.0))
                                            .py(px(4.0))
                                            .rounded(px(7.0))
                                            .bg(rgb(p.surface))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.muted = false;
                                                this.backend.set_volume(this.snap.volume - 0.1);
                                                this.snap = this.backend.snap.lock().unwrap().clone();
                                                cx.notify();
                                            }))
                                            .child("-"),
                                    )
                                    .child(
                                        div()
                                            .w(px(34.0))
                                            .text_size(px(12.0))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child(format!("{vol_pct}%")),
                                    )
                                    .child(
                                        div()
                                            .id("pb-vup")
                                            .px(px(7.0))
                                            .py(px(4.0))
                                            .rounded(px(7.0))
                                            .bg(rgb(p.surface))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.muted = false;
                                                this.backend.set_volume(this.snap.volume + 0.1);
                                                this.snap = this.backend.snap.lock().unwrap().clone();
                                                cx.notify();
                                            }))
                                            .child("+"),
                                    ),
                            ),
                    ),
            )
    }
}

fn main() {
    let backend = Backend::new();
    backend.start_init();

    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
        let b = backend.clone();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_, cx| cx.new(|cx| VolnaApp::new(b.clone(), cx)),
        )
        .detach();
        cx.activate(true);
    });
}
