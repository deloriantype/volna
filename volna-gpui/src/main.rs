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
mod icons;
mod theme;

use backend::{Backend, UiSnapshot, format_dur, format_sec, track_key};
use gpui::{
    App, AsyncApp, Bounds, Context, ElementId, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ObjectFit,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, WeakEntity, Window,
    WindowBounds, WindowOptions, div, img, prelude::*, px, relative, rgb, rgba, size,
};
use icons::icon;
use models::Track;
use std::sync::Arc;
use std::time::Duration;
use theme::{AirTheme, ThemeColors, badge_colors, theme_palette};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewTab {
    Wave,
    Search,
    Community,
    Collection,
    Settings,
}

const EQ_LABELS: [&str; 10] = ["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
const EQ_PRESETS: [(&str, &str, [f32; 10]); 6] = [
    ("flat", "Ровный", [0.0; 10]),
    ("bass", "Басы", [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0]),
    ("rock", "Рок", [4.0, 3.0, 1.0, -1.0, -2.0, 0.0, 2.0, 4.0, 5.0, 5.0]),
    ("pop", "Поп", [-1.0, 1.0, 3.0, 4.0, 3.0, 0.0, -1.0, -1.0, 1.0, 2.0]),
    ("vocal", "Вокал", [-2.0, -1.0, 0.0, 2.0, 4.0, 5.0, 4.0, 2.0, 0.0, -1.0]),
    ("edm", "Клуб", [5.0, 4.0, 2.0, 0.0, -1.0, 1.0, 3.0, 4.0, 5.0, 4.0]),
];

struct VolnaApp {
    backend: Arc<Backend>,
    snap: UiSnapshot,
    tab: ViewTab,
    prev_tab: ViewTab,
    collection_sub: &'static str,
    theme: AirTheme,
    mood_idx: usize,
    queue_open: bool,
    eq_open: bool,
    fullscreen_open: bool,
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
                if let Some(app) = this.upgrade() {
                    let _ = app.update(cx, |state, cx| {
                        let audio_changed = state.backend.poll_audio_tick();
                        let new_rev = state.backend.snap.lock().unwrap().revision;
                        if audio_changed || new_rev != state.snap.revision {
                            state.snap = state.backend.snap.lock().unwrap().clone();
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
            prev_tab: ViewTab::Wave,
            collection_sub: "yandex",
            theme: AirTheme::Adaptive,
            mood_idx: 0,
            queue_open: false,
            eq_open: false,
            fullscreen_open: false,
            search_input: String::new(),
            search_focused: false,
            muted: false,
            prev_vol: 0.8,
            focus_handle: cx.focus_handle(),
        }
    }

    fn go_tab(&mut self, next: ViewTab) {
        if self.tab != next {
            self.prev_tab = self.tab;
            self.tab = next;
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
                        self.go_tab(ViewTab::Search);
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
                    } else if key.len() == 1
                        && !event.keystroke.modifiers.control
                        && !event.keystroke.modifiers.alt
                    {
                        self.search_input.push_str(key);
                        cx.notify();
                    }
                }
            }
            return;
        }

        if key == "escape" {
            if self.fullscreen_open {
                self.fullscreen_open = false;
                cx.notify();
                return;
            }
            if self.eq_open {
                self.eq_open = false;
                cx.notify();
                return;
            }
            if self.queue_open {
                self.queue_open = false;
                cx.notify();
                return;
            }
        }

        if key == "space" {
            self.backend.toggle_play();
            self.snap = self.backend.snap.lock().unwrap().clone();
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
            .border_color(rgba(p.border))
            .flex()
            .items_center()
            .justify_center();

        if let Some(rimg) = cached {
            base.child(
                img(rimg)
                    .w(px(size_px))
                    .h(px(size_px))
                    .object_fit(ObjectFit::Cover),
            )
        } else {
            base.child(icon(icons::ICON_DISC, size_px * 0.38, p.muted))
        }
    }

    fn badge_pill(source: &crate::models::TrackSource) -> impl IntoElement {
        let (fg, bg, br, lbl) = badge_colors(source);
        div()
            .px(px(6.0))
            .py(px(1.5))
            .rounded(px(5.0))
            .bg(rgba(bg))
            .border_1()
            .border_color(rgba(br))
            .text_color(rgb(fg))
            .text_size(px(10.0))
            .font_weight(FontWeight::BOLD)
            .flex_shrink_0()
            .child(lbl)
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
        let (_, _, _, _) = badge_colors(&t.source);
        let list_for_click = list_clone.to_vec();
        let backend_c = self.backend.clone();
        let is_liked = self.snap.liked_keys.contains(&track_key(t));
        let track_for_like = t.clone();
        let backend_like = self.backend.clone();

        div()
            .id(ElementId::Name(SharedString::from(format!("{prefix}-{idx}"))))
            .w_full()
            .px(px(10.0))
            .py(px(7.0))
            .rounded(px(11.0))
            .bg(if is_cur { rgba(p.accent_soft) } else { rgba(0x00000000) })
            .border_1()
            .border_color(if is_cur { rgba(p.border) } else { rgba(0x00000000) })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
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
                    .gap(px(10.0))
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .w(px(22.0))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.0))
                            .text_color(if is_cur { rgb(p.accent) } else { rgb(p.muted) })
                            .font_weight(FontWeight::BOLD)
                            .child(if is_cur {
                                icon(icons::ICON_PLAY, 12.0, p.accent).into_any_element()
                            } else {
                                div().child(format!("{}", idx + 1)).into_any_element()
                            }),
                    )
                    .child(self.cover_box(t.cover_url.as_deref(), 38.0, 8.0, p.surface, p))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .flex_1()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if is_cur { rgb(p.accent) } else { rgb(p.ink) })
                                    .child(t.title.clone()),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(11.5))
                                    .text_color(rgb(p.muted))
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
                            .p(px(5.0))
                            .rounded(px(8.0))
                            .flex_shrink_0()
                            .hover(|s| s.bg(rgb(p.surface)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                backend_like.toggle_like(track_for_like.clone());
                                this.snap = backend_like.snap.lock().unwrap().clone();
                                cx.notify();
                            }))
                            .child(icon(
                                icons::ICON_HEART,
                                14.0,
                                if is_liked { 0xef4444 } else { p.muted },
                            )),
                    )
                    .child(Self::badge_pill(&t.source))
                    .child(
                        div()
                            .w(px(38.0))
                            .flex_shrink_0()
                            .text_size(px(12.0))
                            .text_color(rgb(p.muted))
                            .child(dur),
                    ),
            )
    }

    fn render_eq_modal(&self, p: &ThemeColors, cx: &mut Context<Self>) -> impl IntoElement {
        let eq_on = self.snap.eq_enabled;
        let bands = self.snap.eq_bands;
        let preset = self.snap.eq_preset.clone();
        let speed = self.snap.playback_speed;
        let reverb = self.snap.reverb_mix;

        div()
            .id("eq-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000099))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.eq_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("eq-modal")
                    .w(px(620.0))
                    .p(px(22.0))
                    .rounded(px(22.0))
                    .bg(rgb(p.card))
                    .border_1()
                    .border_color(rgba(p.border))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.stop_propagation();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(icon(icons::ICON_SLIDERS, 18.0, p.accent))
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .font_weight(FontWeight::BOLD)
                                            .child("Эквалайзер и эффекты"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .id("eq-toggle")
                                            .px(px(14.0))
                                            .py(px(5.0))
                                            .rounded(px(99.0))
                                            .cursor_pointer()
                                            .bg(if eq_on { rgb(p.accent) } else { rgb(p.surface) })
                                            .text_color(if eq_on { rgb(0xffffff) } else { rgb(p.muted) })
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::BOLD)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.backend.set_eq(!eq_on, bands, &preset, speed, reverb);
                                                this.snap = this.backend.snap.lock().unwrap().clone();
                                                cx.notify();
                                            }))
                                            .child(if eq_on { "Вкл" } else { "Выкл" }),
                                    )
                                    .child(
                                        div()
                                            .id("eq-close")
                                            .p(px(6.0))
                                            .rounded(px(99.0))
                                            .bg(rgb(p.surface))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.eq_open = false;
                                                cx.notify();
                                            }))
                                            .child(icon(icons::ICON_X, 15.0, p.ink)),
                                    ),
                            ),
                    )
                    // Presets
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .children(EQ_PRESETS.iter().map(|(id, label, pbands)| {
                                let active = self.snap.eq_preset == *id;
                                let pid = *id;
                                let p_arr = *pbands;
                                div()
                                    .id(ElementId::Name(SharedString::from(format!("eq-p-{pid}"))))
                                    .px(px(11.0))
                                    .py(px(5.0))
                                    .rounded(px(99.0))
                                    .cursor_pointer()
                                    .bg(if active { rgba(p.accent_soft) } else { rgb(p.surface) })
                                    .border_1()
                                    .border_color(if active { rgb(p.accent) } else { rgba(p.border) })
                                    .text_color(if active { rgb(p.accent) } else { rgb(p.ink) })
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.backend.set_eq(true, p_arr, pid, speed, reverb);
                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                        cx.notify();
                                    }))
                                    .child(*label)
                            })),
                    )
                    // 10 Bands
                    .child(
                        div()
                            .p(px(14.0))
                            .rounded(px(14.0))
                            .bg(rgb(p.surface))
                            .border_1()
                            .border_color(rgba(p.border))
                            .flex()
                            .items_end()
                            .justify_between()
                            .gap(px(8.0))
                            .children((0..10).map(|i| {
                                let val = bands[i];
                                let pct = ((val + 12.0) / 24.0).clamp(0.0, 1.0);
                                let preset_c = self.snap.eq_preset.clone();
                                let preset_c2 = preset_c.clone();
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(p.ink))
                                            .child(if val > 0.0 { format!("+{val:.0}") } else { format!("{val:.0}") }),
                                    )
                                    .child(
                                        div()
                                            .id(ElementId::Name(SharedString::from(format!("eq-up-{i}"))))
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .rounded(px(5.0))
                                            .bg(rgb(p.card))
                                            .text_size(px(10.0))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let mut nb = this.snap.eq_bands;
                                                nb[i] = (nb[i] + 2.0).min(12.0);
                                                this.backend.set_eq(true, nb, &preset_c, speed, reverb);
                                                this.snap = this.backend.snap.lock().unwrap().clone();
                                                cx.notify();
                                            }))
                                            .child("+"),
                                    )
                                    .child(
                                        div()
                                            .w(px(8.0))
                                            .h(px(86.0))
                                            .rounded(px(4.0))
                                            .bg(rgb(p.card))
                                            .flex()
                                            .flex_col()
                                            .justify_end()
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .w_full()
                                                    .h(relative(pct))
                                                    .bg(rgb(p.accent)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id(ElementId::Name(SharedString::from(format!("eq-dn-{i}"))))
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .rounded(px(5.0))
                                            .bg(rgb(p.card))
                                            .text_size(px(10.0))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let mut nb = this.snap.eq_bands;
                                                nb[i] = (nb[i] - 2.0).max(-12.0);
                                                this.backend.set_eq(true, nb, &preset_c2, speed, reverb);
                                                this.snap = this.backend.snap.lock().unwrap().clone();
                                                cx.notify();
                                            }))
                                            .child("-"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(rgb(p.muted))
                                            .child(EQ_LABELS[i]),
                                    )
                            })),
                    )
                    // Speed & Reverb row
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .p(px(10.0))
                                    .rounded(px(12.0))
                                    .bg(rgb(p.surface))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(12.0)).child(format!("Скорость: {speed:.2}x")))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .id("spd-dn")
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .bg(rgb(p.card))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener({
                                                        let pr = self.snap.eq_preset.clone();
                                                        move |this, _, _, cx| {
                                                            let ns = (this.snap.playback_speed - 0.05).max(0.75);
                                                            this.backend.set_eq(this.snap.eq_enabled, this.snap.eq_bands, &pr, ns, this.snap.reverb_mix);
                                                            this.snap = this.backend.snap.lock().unwrap().clone();
                                                            cx.notify();
                                                        }
                                                    }))
                                                    .child("-"),
                                            )
                                            .child(
                                                div()
                                                    .id("spd-up")
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .bg(rgb(p.card))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener({
                                                        let pr = self.snap.eq_preset.clone();
                                                        move |this, _, _, cx| {
                                                            let ns = (this.snap.playback_speed + 0.05).min(1.25);
                                                            this.backend.set_eq(this.snap.eq_enabled, this.snap.eq_bands, &pr, ns, this.snap.reverb_mix);
                                                            this.snap = this.backend.snap.lock().unwrap().clone();
                                                            cx.notify();
                                                        }
                                                    }))
                                                    .child("+"),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .p(px(10.0))
                                    .rounded(px(12.0))
                                    .bg(rgb(p.surface))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(12.0)).child(format!("Reverb: {}%", (reverb * 100.0).round() as u32)))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .id("rev-dn")
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .bg(rgb(p.card))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener({
                                                        let pr = self.snap.eq_preset.clone();
                                                        move |this, _, _, cx| {
                                                            let nr = (this.snap.reverb_mix - 0.1).max(0.0);
                                                            this.backend.set_eq(this.snap.eq_enabled, this.snap.eq_bands, &pr, this.snap.playback_speed, nr);
                                                            this.snap = this.backend.snap.lock().unwrap().clone();
                                                            cx.notify();
                                                        }
                                                    }))
                                                    .child("-"),
                                            )
                                            .child(
                                                div()
                                                    .id("rev-up")
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .bg(rgb(p.card))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener({
                                                        let pr = self.snap.eq_preset.clone();
                                                        move |this, _, _, cx| {
                                                            let nr = (this.snap.reverb_mix + 0.1).min(1.0);
                                                            this.backend.set_eq(this.snap.eq_enabled, this.snap.eq_bands, &pr, this.snap.playback_speed, nr);
                                                            this.snap = this.backend.snap.lock().unwrap().clone();
                                                            cx.notify();
                                                        }
                                                    }))
                                                    .child("+"),
                                            ),
                                    ),
                            ),
                    ),
            )
    }

    fn render_fullscreen(&self, p: &ThemeColors, cx: &mut Context<Self>) -> impl IntoElement {
        let cur = self.snap.current_track.clone();
        let title = cur.as_ref().map(|t| t.title.clone()).unwrap_or_else(|| "Volna".to_string());
        let artist = cur
            .as_ref()
            .map(|t| t.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "))
            .unwrap_or_default();
        let pos_ms = (self.snap.pos_secs * 1000.0) as u64;
        let active_lyr = self
            .snap
            .lyrics
            .iter()
            .rposition(|l| l.time_ms <= pos_ms + 250);

        div()
            .id("fs-overlay")
            .absolute()
            .inset_0()
            .bg(rgb(p.bg))
            .p(px(32.0))
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.muted))
                            .child("ПОЛНОЭКРАННЫЙ ПЛЕЕР"),
                    )
                    .child(
                        div()
                            .id("fs-close")
                            .p(px(8.0))
                            .rounded(px(99.0))
                            .bg(rgb(p.surface))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.fullscreen_open = false;
                                cx.notify();
                            }))
                            .child(icon(icons::ICON_X, 18.0, p.ink)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(48.0))
                    .child(
                        div()
                            .w(px(320.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(16.0))
                            .child(self.cover_box(
                                cur.as_ref().and_then(|t| t.cover_url.as_deref()),
                                280.0,
                                22.0,
                                p.surface,
                                p,
                            ))
                            .child(
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(22.0))
                                    .font_weight(FontWeight::BOLD)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(14.0))
                                    .text_color(rgb(p.muted))
                                    .child(artist),
                            ),
                    )
                    .child(
                        div()
                            .id("fs-lyrics-scroll")
                            .w(px(460.0))
                            .h(px(420.0))
                            .overflow_y_scroll()
                            .p(px(20.0))
                            .rounded(px(20.0))
                            .bg(rgb(p.card))
                            .border_1()
                            .border_color(rgba(p.border))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .when(self.snap.lyrics.is_empty(), |el| {
                                el.child(
                                    div()
                                        .text_size(px(14.0))
                                        .text_color(rgb(p.muted))
                                        .child("Текст для этого трека не найден"),
                                )
                            })
                            .children(self.snap.lyrics.iter().enumerate().map(|(i, line)| {
                                let is_act = active_lyr == Some(i);
                                div()
                                    .text_size(if is_act { px(19.0) } else { px(15.0) })
                                    .font_weight(if is_act { FontWeight::BOLD } else { FontWeight::MEDIUM })
                                    .text_color(if is_act { rgb(p.ink) } else { rgb(p.muted) })
                                    .child(line.text.clone())
                            })),
                    ),
            )
    }
}

impl Render for VolnaApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme_palette(self.theme, self.snap.accent_a);
        let win_w = f32::from(window.viewport_size().width);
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
            .unwrap_or_else(|| "Выбери трек или включи волну".to_string());
        let cur_artist = cur_track
            .as_ref()
            .map(|t| t.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "))
            .unwrap_or_else(|| "Volna".to_string());
        let cur_liked = cur_track
            .as_ref()
            .map(|t| self.snap.liked_keys.contains(&track_key(t)))
            .unwrap_or(false);

        let prog_frac = if self.snap.dur_secs > 0.0 {
            (self.snap.pos_secs / self.snap.dur_secs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let vol_frac = if self.muted { 0.0 } else { self.snap.volume.clamp(0.0, 1.0) };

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

        let qual_label = match self.snap.audio_quality.as_str() {
            "lossless" => "FLAC",
            "normal" => "192",
            _ => "320",
        };

        let repeat_icon = if self.snap.repeat_mode == "one" {
            icons::ICON_REPEAT_1
        } else {
            icons::ICON_REPEAT
        };
        let repeat_col = if self.snap.repeat_mode != "none" {
            p.accent
        } else {
            p.muted
        };

        div()
            .size_full()
            .relative()
            .font_family("Segoe UI")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .flex()
            .flex_col()
            .bg(rgb(p.bg))
            .text_color(rgb(p.ink))
            // Main workspace row (Sidebar + Center + Optional Queue)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    // Left Sidebar (236px fixed)
                    .child(
                        div()
                            .w(px(236.0))
                            .flex_shrink_0()
                            .h_full()
                            .bg(rgb(p.sidebar))
                            .border_r_1()
                            .border_color(rgba(p.border))
                            .p(px(14.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            // Brand logo (centered wordmark-transparent.png)
                            .child(
                                div()
                                    .id("brand-home")
                                    .h(px(48.0))
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.go_tab(ViewTab::Wave);
                                        cx.notify();
                                    }))
                                    .child(if let Some(wm) = self.backend.wordmark.clone() {
                                        div().child(
                                            img(wm)
                                                .h(px(36.0))
                                                .w(px(150.0))
                                                .object_fit(ObjectFit::Contain),
                                        )
                                    } else {
                                        div()
                                            .text_size(px(20.0))
                                            .font_weight(FontWeight::BOLD)
                                            .child("Volna")
                                    }),
                            )
                            // Primary navigation
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .children([
                                        (ViewTab::Search, "Поиск", icons::ICON_SEARCH),
                                        (ViewTab::Wave, "Главная", icons::ICON_HOME),
                                        (ViewTab::Community, "Сообщество", icons::ICON_USERS),
                                        (ViewTab::Collection, "Коллекция", icons::ICON_LIBRARY),
                                    ].into_iter().map(|(t, label, ic)| {
                                        let active = self.tab == t;
                                        div()
                                            .id(ElementId::Name(SharedString::from(format!("nav-{label}"))))
                                            .relative()
                                            .px(px(12.0))
                                            .py(px(9.0))
                                            .rounded(px(11.0))
                                            .cursor_pointer()
                                            .bg(if active { rgba(p.accent_soft) } else { rgba(0x00000000) })
                                            .text_color(if active { rgb(p.ink) } else { rgb(p.muted) })
                                            .font_weight(if active { FontWeight::BOLD } else { FontWeight::SEMIBOLD })
                                            .text_size(px(13.5))
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .hover(|s| s.bg(rgb(p.surface_hover)))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.go_tab(t);
                                                if t == ViewTab::Collection && this.snap.collection_tracks.is_empty() {
                                                    this.backend.load_collection(this.collection_sub);
                                                }
                                                cx.notify();
                                            }))
                                            .when(active, |el| {
                                                el.child(
                                                    div()
                                                        .absolute()
                                                        .left(px(2.0))
                                                        .top(px(8.0))
                                                        .bottom(px(8.0))
                                                        .w(px(3.0))
                                                        .rounded(px(2.0))
                                                        .bg(rgb(p.accent)),
                                                )
                                            })
                                            .child(icon(ic, 17.0, if active { p.accent } else { p.muted }))
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .flex_1()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .child(label),
                                            )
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
                                            .font_weight(FontWeight::BOLD)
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
                                                .gap(px(9.0))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.go_tab(ViewTab::Collection);
                                                    this.collection_sub = "yandex";
                                                    this.backend.load_collection("yandex");
                                                    cx.notify();
                                                }))
                                                .child(icon(icons::ICON_HEART, 14.0, 0xfacc15))
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .flex_1()
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_ellipsis()
                                                        .text_size(px(12.5))
                                                        .child("Мне нравится · ЯМ"),
                                                ),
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
                                                .gap(px(9.0))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.go_tab(ViewTab::Collection);
                                                    this.collection_sub = "spotify";
                                                    this.backend.load_collection("spotify");
                                                    cx.notify();
                                                }))
                                                .child(icon(icons::ICON_DISC, 14.0, 0x1db954))
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .flex_1()
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_ellipsis()
                                                        .text_size(px(12.5))
                                                        .child("Spotify Лайки"),
                                                ),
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
                                                .gap(px(9.0))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.go_tab(ViewTab::Collection);
                                                    this.collection_sub = "soundcloud";
                                                    this.backend.load_collection("soundcloud");
                                                    cx.notify();
                                                }))
                                                .child(icon(icons::ICON_HEART, 14.0, 0xfb923c))
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .flex_1()
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_ellipsis()
                                                        .text_size(px(12.5))
                                                        .child("SoundCloud Лайки"),
                                                ),
                                        )
                                    })
                                    .when(self.snap.has_vk, |el| {
                                        el.child(
                                            div()
                                                .id("shelf-vk")
                                                .px(px(10.0))
                                                .py(px(7.0))
                                                .rounded(px(10.0))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgb(p.surface_hover)))
                                                .flex()
                                                .items_center()
                                                .gap(px(9.0))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.go_tab(ViewTab::Collection);
                                                    this.collection_sub = "vk";
                                                    this.backend.load_collection("vk");
                                                    cx.notify();
                                                }))
                                                .child(icon(icons::ICON_DISC, 14.0, 0x4c9aff))
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .flex_1()
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_ellipsis()
                                                        .text_size(px(12.5))
                                                        .child("VK Музыка"),
                                                ),
                                        )
                                    })
                                    .children(self.snap.playlists.iter().take(16).enumerate().map(|(i, pl)| {
                                        let pl_click = pl.clone();
                                        div()
                                            .id(ElementId::Name(SharedString::from(format!("sb-pl-{i}"))))
                                            .px(px(10.0))
                                            .py(px(6.0))
                                            .rounded(px(9.0))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgb(p.surface_hover)))
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.go_tab(ViewTab::Collection);
                                                this.backend.open_playlist(pl_click.clone());
                                                this.snap = this.backend.snap.lock().unwrap().clone();
                                                cx.notify();
                                            }))
                                            .child(self.cover_box(pl.cover_url.as_deref(), 22.0, 5.0, p.surface, &p))
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .flex_1()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .text_size(px(12.0))
                                                    .text_color(rgb(p.muted))
                                                    .child(pl.title.clone()),
                                            )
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
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .flex()
                                    .items_center()
                                    .gap(px(9.0))
                                    .hover(|s| s.bg(rgb(p.surface_hover)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.go_tab(ViewTab::Settings);
                                        cx.notify();
                                    }))
                                    .child(icon(icons::ICON_SETTINGS, 16.0, if self.tab == ViewTab::Settings { p.accent } else { p.muted }))
                                    .child("Настройки"),
                            ),
                    )
                    // Center Workspace
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            // Topbar (56px fixed)
                            .child(
                                div()
                                    .h(px(56.0))
                                    .flex_shrink_0()
                                    .w_full()
                                    .bg(rgb(p.topbar))
                                    .px(px(20.0))
                                    .border_b_1()
                                    .border_color(rgba(p.border))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .min_w_0()
                                            .flex_1()
                                            .child(
                                                div()
                                                    .id("top-back")
                                                    .w(px(32.0))
                                                    .h(px(32.0))
                                                    .rounded(px(16.0))
                                                    .bg(rgb(p.surface))
                                                    .border_1()
                                                    .border_color(rgba(p.border))
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(p.surface_hover)))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        let prev = this.prev_tab;
                                                        this.go_tab(prev);
                                                        cx.notify();
                                                    }))
                                                    .child(icon(icons::ICON_CHEVRON_LEFT, 16.0, p.ink)),
                                            )
                                            .child(
                                                div()
                                                    .id("top-refresh")
                                                    .w(px(32.0))
                                                    .h(px(32.0))
                                                    .rounded(px(16.0))
                                                    .bg(rgb(p.surface))
                                                    .border_1()
                                                    .border_color(rgba(p.border))
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(p.surface_hover)))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.backend.load_wave(moods[this.mood_idx].0);
                                                        cx.notify();
                                                    }))
                                                    .child(icon(icons::ICON_REFRESH, 14.0, p.ink)),
                                            )
                                            // Search input bar
                                            .child(
                                                div()
                                                    .id("top-search-box")
                                                    .w(px(360.0))
                                                    .max_w_full()
                                                    .h(px(36.0))
                                                    .px(px(12.0))
                                                    .rounded(px(18.0))
                                                    .bg(rgb(p.surface))
                                                    .border_1()
                                                    .border_color(if self.search_focused { rgb(p.accent) } else { rgba(p.border) })
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .cursor_text()
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.search_focused = true;
                                                        this.focus_handle.focus(window, cx);
                                                        cx.notify();
                                                    }))
                                                    .child(icon(icons::ICON_SEARCH, 15.0, p.muted))
                                                    .child(
                                                        div()
                                                            .min_w_0()
                                                            .flex_1()
                                                            .overflow_hidden()
                                                            .whitespace_nowrap()
                                                            .text_ellipsis()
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
                                                                .id("search-clr")
                                                                .p(px(3.0))
                                                                .rounded(px(99.0))
                                                                .cursor_pointer()
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.search_input.clear();
                                                                    cx.notify();
                                                                }))
                                                                .child(icon(icons::ICON_X, 13.0, p.muted)),
                                                        )
                                                    }),
                                            ),
                                    )
                                    // Right Topbar pills
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .flex_shrink_0()
                                            .when(!self.snap.status_msg.is_empty(), |el| {
                                                el.child(
                                                    div()
                                                        .max_w(px(210.0))
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_ellipsis()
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
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(p.surface_hover)))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.theme = this.theme.next();
                                                        cx.notify();
                                                    }))
                                                    .child(icon(icons::ICON_PALETTE, 14.0, p.accent))
                                                    .child(self.theme.label()),
                                            )
                                            .child(
                                                div()
                                                    .max_w(px(150.0))
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .px(px(12.0))
                                                    .py(px(6.0))
                                                    .rounded(px(99.0))
                                                    .bg(rgb(p.surface))
                                                    .border_1()
                                                    .border_color(rgba(p.border))
                                                    .text_size(px(12.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .child(user_label),
                                            ),
                                    ),
                            )
                            // Scrollable Main View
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
                                            // Hero Моя волна
                                            div()
                                                .w_full()
                                                .p(px(22.0))
                                                .rounded(px(22.0))
                                                .bg(rgb(p.wave_hero_bg))
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap(px(14.0))
                                                // Stepped 5-cover carousel
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .gap(px(14.0))
                                                        .child(
                                                            div()
                                                                .id("hero-prev")
                                                                .w(px(34.0))
                                                                .h(px(34.0))
                                                                .rounded(px(17.0))
                                                                .bg(rgb(p.surface))
                                                                .border_1()
                                                                .border_color(rgba(p.border))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .cursor_pointer()
                                                                .hover(|s| s.bg(rgb(p.surface_hover)))
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.backend.prev();
                                                                    this.snap = this.backend.snap.lock().unwrap().clone();
                                                                    cx.notify();
                                                                }))
                                                                .child(icon(icons::ICON_CHEVRON_LEFT, 16.0, p.ink)),
                                                        )
                                                        .child(self.cover_box(cover_pool.get(2).and_then(|t| t.cover_url.as_deref()), 76.0, 12.0, p.surface, &p))
                                                        .child(self.cover_box(cover_pool.get(1).and_then(|t| t.cover_url.as_deref()), 108.0, 16.0, p.surface, &p))
                                                        .child(
                                                            div()
                                                                .id("hero-center-play")
                                                                .relative()
                                                                .w(px(164.0))
                                                                .h(px(164.0))
                                                                .rounded(px(22.0))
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
                                                                .child(self.cover_box(center_cov, 164.0, 20.0, p.accent, &p))
                                                                .child(
                                                                    div()
                                                                        .absolute()
                                                                        .inset_0()
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .child(
                                                                            div()
                                                                                .w(px(50.0))
                                                                                .h(px(50.0))
                                                                                .rounded(px(25.0))
                                                                                .bg(rgba(0x000000aa))
                                                                                .flex()
                                                                                .items_center()
                                                                                .justify_center()
                                                                                .child(icon(
                                                                                    if self.snap.is_playing { icons::ICON_PAUSE } else { icons::ICON_PLAY },
                                                                                    20.0,
                                                                                    0xffffff,
                                                                                )),
                                                                        ),
                                                                ),
                                                        )
                                                        .child(self.cover_box(cover_pool.get(3).and_then(|t| t.cover_url.as_deref()), 108.0, 16.0, p.surface, &p))
                                                        .child(self.cover_box(cover_pool.get(4).and_then(|t| t.cover_url.as_deref()), 76.0, 12.0, p.surface, &p))
                                                        .child(
                                                            div()
                                                                .id("hero-next")
                                                                .w(px(34.0))
                                                                .h(px(34.0))
                                                                .rounded(px(17.0))
                                                                .bg(rgb(p.surface))
                                                                .border_1()
                                                                .border_color(rgba(p.border))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .cursor_pointer()
                                                                .hover(|s| s.bg(rgb(p.surface_hover)))
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.backend.next();
                                                                    this.snap = this.backend.snap.lock().unwrap().clone();
                                                                    cx.notify();
                                                                }))
                                                                .child(icon(icons::ICON_CHEVRON_RIGHT, 16.0, p.ink)),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .w(px(540.0))
                                                        .max_w_full()
                                                        .flex()
                                                        .flex_col()
                                                        .items_center()
                                                        .gap(px(3.0))
                                                        .child(
                                                            div()
                                                                .text_size(px(24.0))
                                                                .font_weight(FontWeight::BOLD)
                                                                .child("Моя волна"),
                                                        )
                                                        .child(
                                                            div()
                                                                .w_full()
                                                                .overflow_hidden()
                                                                .whitespace_nowrap()
                                                                .text_ellipsis()
                                                                .text_size(px(13.0))
                                                                .text_color(rgb(p.muted))
                                                                .flex()
                                                                .justify_center()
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
                                                        .gap(px(7.0))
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
                                                                .border_color(if active { rgb(p.accent) } else { rgba(p.border) })
                                                                .text_color(if active { rgb(0xffffff) } else { rgb(p.ink) })
                                                                .text_size(px(12.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.mood_idx = idx;
                                                                    this.backend.load_wave(mood_id);
                                                                    cx.notify();
                                                                }))
                                                                .child(*label)
                                                        })),
                                                )
                                                // Logged-in Wave source toggles
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .justify_center()
                                                        .gap(px(6.0))
                                                        .children([
                                                            ("ym", "Яндекс", self.snap.has_ym, self.snap.mix_ym),
                                                            ("sp", "Spotify", self.snap.has_sp, self.snap.mix_sp),
                                                            ("sc", "SoundCloud", self.snap.has_sc, self.snap.mix_sc),
                                                            ("vk", "VK", self.snap.has_vk, self.snap.mix_vk),
                                                        ].into_iter().filter(|(_, _, logged_in, _)| *logged_in).map(|(id, name, _, chosen)| {
                                                            let m_id = moods[self.mood_idx].0;
                                                            div()
                                                                .id(ElementId::Name(SharedString::from(format!("wsrc-{id}"))))
                                                                .px(px(10.0))
                                                                .py(px(4.0))
                                                                .rounded(px(99.0))
                                                                .cursor_pointer()
                                                                .bg(if chosen { rgba(p.accent_soft) } else { rgb(p.surface) })
                                                                .border_1()
                                                                .border_color(if chosen { rgb(p.accent) } else { rgba(p.border) })
                                                                .text_color(if chosen { rgb(p.accent) } else { rgb(p.muted) })
                                                                .text_size(px(11.5))
                                                                .font_weight(FontWeight::BOLD)
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.backend.toggle_wave_source(id, m_id);
                                                                    this.snap = this.backend.snap.lock().unwrap().clone();
                                                                    cx.notify();
                                                                }))
                                                                .child(name)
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
                                                            .font_weight(FontWeight::BOLD)
                                                            .child("Недавно слушали"),
                                                    )
                                                    .child(
                                                        div()
                                                            .w_full()
                                                            .overflow_hidden()
                                                            .flex()
                                                            .gap(px(10.0))
                                                            .children(rec.iter().take(7).enumerate().map(|(idx, t)| {
                                                                let r_list = rec.clone();
                                                                let art = t.artists.first().map(|a| a.name.clone()).unwrap_or_default();
                                                                div()
                                                                    .id(ElementId::Name(SharedString::from(format!("rec-{idx}"))))
                                                                    .w(px(128.0))
                                                                    .flex_shrink_0()
                                                                    .p(px(8.0))
                                                                    .rounded(px(13.0))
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
                                                                    .child(self.cover_box(t.cover_url.as_deref(), 110.0, 9.0, p.surface, &p))
                                                                    .child(
                                                                        div()
                                                                            .w_full()
                                                                            .overflow_hidden()
                                                                            .whitespace_nowrap()
                                                                            .text_ellipsis()
                                                                            .text_size(px(12.0))
                                                                            .font_weight(FontWeight::BOLD)
                                                                            .child(t.title.clone()),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .w_full()
                                                                            .overflow_hidden()
                                                                            .whitespace_nowrap()
                                                                            .text_ellipsis()
                                                                            .text_size(px(11.0))
                                                                            .text_color(rgb(p.muted))
                                                                            .child(art),
                                                                    )
                                                            })),
                                                    ),
                                            )
                                        })
                                        // 2-column Wave Queue + Top Chart
                                        .child(
                                            div()
                                                .w_full()
                                                .flex()
                                                .gap(px(16.0))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .p(px(14.0))
                                                        .rounded(px(16.0))
                                                        .bg(rgb(p.card))
                                                        .border_1()
                                                        .border_color(rgba(p.border))
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(6.0))
                                                        .child(
                                                            div()
                                                                .px(px(6.0))
                                                                .pb(px(4.0))
                                                                .text_size(px(15.0))
                                                                .font_weight(FontWeight::BOLD)
                                                                .child("Очередь волны"),
                                                        )
                                                        .children(
                                                            wave_pool
                                                                .iter()
                                                                .take(20)
                                                                .enumerate()
                                                                .map(|(idx, t)| self.render_track_row(idx, t, &wave_pool, "wv", &p, cx)),
                                                        ),
                                                )
                                                .when(!self.snap.chart_tracks.is_empty(), |el2| {
                                                    let ch = self.snap.chart_tracks.clone();
                                                    el2.child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .p(px(14.0))
                                                            .rounded(px(16.0))
                                                            .bg(rgb(p.card))
                                                            .border_1()
                                                            .border_color(rgba(p.border))
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(6.0))
                                                            .child(
                                                                div()
                                                                    .px(px(6.0))
                                                                    .pb(px(4.0))
                                                                    .text_size(px(15.0))
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .child("Топ чарт"),
                                                            )
                                                            .children(
                                                                ch.iter()
                                                                    .take(20)
                                                                    .enumerate()
                                                                    .map(|(idx, t)| self.render_track_row(idx, t, &ch, "ch", &p, cx)),
                                                            ),
                                                    )
                                                }),
                                        )
                                    })
                                    // SEARCH VIEW
                                    .when(self.tab == ViewTab::Search, |el| {
                                        let srch = self.snap.search_tracks.clone();
                                        el.child(
                                            div()
                                                .text_size(px(20.0))
                                                .font_weight(FontWeight::BOLD)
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
                                        let sel_pl = self.snap.selected_playlist.clone();
                                        el.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(12.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(10.0))
                                                        .when(sel_pl.is_some(), |el2| {
                                                            el2.child(
                                                                div()
                                                                    .id("col-pl-back")
                                                                    .px(px(10.0))
                                                                    .py(px(5.0))
                                                                    .rounded(px(99.0))
                                                                    .bg(rgb(p.surface))
                                                                    .border_1()
                                                                    .border_color(rgba(p.border))
                                                                    .text_size(px(12.0))
                                                                    .cursor_pointer()
                                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                                        this.backend.load_collection(this.collection_sub);
                                                                        cx.notify();
                                                                    }))
                                                                    .child("← Назад"),
                                                            )
                                                        })
                                                        .child(
                                                            div()
                                                                .text_size(px(22.0))
                                                                .font_weight(FontWeight::BOLD)
                                                                .child(sel_pl.as_ref().map(|pl| pl.title.clone()).unwrap_or_else(|| "Моя коллекция".to_string())),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .gap(px(6.0))
                                                        .children([
                                                            ("yandex", "Яндекс", self.snap.has_ym),
                                                            ("spotify", "Spotify", self.snap.has_sp),
                                                            ("soundcloud", "SoundCloud", self.snap.has_sc),
                                                            ("vk", "VK", self.snap.has_vk),
                                                        ].into_iter().filter(|(_, _, ok)| *ok).map(|(id, name, _)| {
                                                            let active = sel_pl.is_none() && self.collection_sub == id;
                                                            div()
                                                                .id(ElementId::Name(SharedString::from(format!("col-{id}"))))
                                                                .px(px(12.0))
                                                                .py(px(6.0))
                                                                .rounded(px(99.0))
                                                                .cursor_pointer()
                                                                .bg(if active { rgb(p.accent) } else { rgb(p.surface) })
                                                                .border_1()
                                                                .border_color(rgba(p.border))
                                                                .text_color(if active { rgb(0xffffff) } else { rgb(p.ink) })
                                                                .text_size(px(12.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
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
                                                .take(50)
                                                .enumerate()
                                                .map(|(idx, t)| self.render_track_row(idx, t, &col, "cl", &p, cx)),
                                        )
                                    })
                                    // COMMUNITY VIEW
                                    .when(self.tab == ViewTab::Community, |el| {
                                        el.child(
                                            div()
                                                .p(px(22.0))
                                                .rounded(px(18.0))
                                                .bg(rgb(p.card))
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .flex()
                                                .flex_col()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .text_size(px(20.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .child("Сообщество и Volna Jam"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(13.0))
                                                        .text_color(rgb(p.muted))
                                                        .child("Облачные комнаты Jam, друзья и чаты находятся в процессе переноса в GPUI-клиент."),
                                                ),
                                        )
                                    })
                                    // SETTINGS VIEW
                                    .when(self.tab == ViewTab::Settings, |el| {
                                        el.child(
                                            div()
                                                .text_size(px(22.0))
                                                .font_weight(FontWeight::BOLD)
                                                .child("Настройки"),
                                        )
                                        // Theme selector cards
                                        .child(
                                            div()
                                                .p(px(16.0))
                                                .rounded(px(16.0))
                                                .bg(rgb(p.card))
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .flex()
                                                .flex_col()
                                                .gap(px(10.0))
                                                .child(div().font_weight(FontWeight::BOLD).child("Оформление (6 тем)"))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap(px(8.0))
                                                        .children(AirTheme::ALL.into_iter().map(|th| {
                                                            let active = self.theme == th;
                                                            div()
                                                                .id(ElementId::Name(SharedString::from(format!("th-{}", th.label()))))
                                                                .px(px(14.0))
                                                                .py(px(8.0))
                                                                .rounded(px(10.0))
                                                                .cursor_pointer()
                                                                .bg(if active { rgb(p.accent) } else { rgb(p.surface) })
                                                                .border_1()
                                                                .border_color(rgba(p.border))
                                                                .text_color(if active { rgb(0xffffff) } else { rgb(p.ink) })
                                                                .text_size(px(12.5))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.theme = th;
                                                                    cx.notify();
                                                                }))
                                                                .child(th.label())
                                                        })),
                                                ),
                                        )
                                        // Audio Quality
                                        .child(
                                            div()
                                                .p(px(16.0))
                                                .rounded(px(16.0))
                                                .bg(rgb(p.card))
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(div().font_weight(FontWeight::BOLD).child("Качество звука"))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .gap(px(6.0))
                                                        .children([
                                                            ("lossless", "FLAC Lossless"),
                                                            ("high", "320 kbps"),
                                                            ("normal", "192 kbps"),
                                                        ].into_iter().map(|(qid, qlbl)| {
                                                            let active = self.snap.audio_quality == qid;
                                                            div()
                                                                .id(ElementId::Name(SharedString::from(format!("aq-{qid}"))))
                                                                .px(px(12.0))
                                                                .py(px(6.0))
                                                                .rounded(px(99.0))
                                                                .cursor_pointer()
                                                                .bg(if active { rgb(p.accent) } else { rgb(p.surface) })
                                                                .text_color(if active { rgb(0xffffff) } else { rgb(p.ink) })
                                                                .text_size(px(12.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.backend.set_audio_quality(qid);
                                                                    this.snap = this.backend.snap.lock().unwrap().clone();
                                                                    cx.notify();
                                                                }))
                                                                .child(qlbl)
                                                        })),
                                                ),
                                        )
                                        // DPI Bypass + Accounts
                                        .child(
                                            div()
                                                .p(px(16.0))
                                                .rounded(px(16.0))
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
                                                        .child(div().font_weight(FontWeight::BOLD).child("Обход DPI (Volna Proxy)"))
                                                        .child(div().text_size(px(12.0)).text_color(rgb(p.muted)).child(if self.snap.dpi_running { "Включён и работает" } else { "Выключен" })),
                                                )
                                                .child(
                                                    div()
                                                        .id("set-dpi")
                                                        .px(px(14.0))
                                                        .py(px(7.0))
                                                        .rounded(px(10.0))
                                                        .cursor_pointer()
                                                        .bg(if self.snap.dpi_enabled { rgb(p.accent) } else { rgb(p.surface) })
                                                        .text_color(if self.snap.dpi_enabled { rgb(0xffffff) } else { rgb(p.ink) })
                                                        .text_size(px(12.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.backend.toggle_dpi();
                                                            this.snap = this.backend.snap.lock().unwrap().clone();
                                                            cx.notify();
                                                        }))
                                                        .child(if self.snap.dpi_enabled { "Выключить" } else { "Включить" }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .p(px(16.0))
                                                .rounded(px(16.0))
                                                .bg(rgb(p.card))
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .flex()
                                                .flex_col()
                                                .gap(px(6.0))
                                                .child(div().font_weight(FontWeight::BOLD).child("Подключённые аккаунты (volna.db)"))
                                                .child(div().text_size(px(12.5)).text_color(rgb(p.muted)).child(format!(
                                                    "Яндекс: {} • Spotify: {} • SoundCloud: {} • VK: {}",
                                                    self.snap.ym_name.as_deref().unwrap_or(if self.snap.has_ym { "подключён" } else { "нет" }),
                                                    self.snap.sp_name.as_deref().unwrap_or(if self.snap.has_sp { "подключён" } else { "нет" }),
                                                    self.snap.sc_name.as_deref().unwrap_or(if self.snap.has_sc { "подключён" } else { "нет" }),
                                                    if self.snap.has_vk { "подключён" } else { "нет" }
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
                                .flex_shrink_0()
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
                                        .child(div().font_weight(FontWeight::BOLD).child(format!("Очередь ({})", q.len())))
                                        .child(
                                            div()
                                                .id("q-close")
                                                .p(px(5.0))
                                                .rounded(px(8.0))
                                                .bg(rgb(p.surface))
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.queue_open = false;
                                                    cx.notify();
                                                }))
                                                .child(icon(icons::ICON_X, 14.0, p.ink)),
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
            // Floating Bottom PlayerBar (82px)
            .child(
                div()
                    .h(px(82.0))
                    .flex_shrink_0()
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
                            // Left Info
                            .child(
                                div()
                                    .w(px(280.0))
                                    .flex_shrink_0()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .id("pb-cov-fs")
                                            .cursor_pointer()
                                            .flex_shrink_0()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.fullscreen_open = !this.fullscreen_open;
                                                cx.notify();
                                            }))
                                            .child(self.cover_box(
                                                cur_track.as_ref().and_then(|t| t.cover_url.as_deref()),
                                                48.0,
                                                10.0,
                                                p.surface,
                                                &p,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w_0()
                                            .flex_1()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .w_full()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .child(
                                                        div()
                                                            .min_w_0()
                                                            .flex_1()
                                                            .overflow_hidden()
                                                            .whitespace_nowrap()
                                                            .text_ellipsis()
                                                            .text_size(px(13.5))
                                                            .font_weight(FontWeight::BOLD)
                                                            .child(cur_title),
                                                    )
                                                    .when_some(cur_track.as_ref(), |el, tr| {
                                                        el.child(Self::badge_pill(&tr.source))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .text_size(px(12.0))
                                                    .text_color(rgb(p.muted))
                                                    .child(cur_artist),
                                            ),
                                    ),
                            )
                            // Center Controls + Timeline
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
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
                                                    .p(px(6.0))
                                                    .rounded(px(8.0))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(p.surface)))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        if let Some(t) = this.snap.current_track.clone() {
                                                            this.backend.toggle_like(t);
                                                            this.snap = this.backend.snap.lock().unwrap().clone();
                                                            cx.notify();
                                                        }
                                                    }))
                                                    .child(icon(icons::ICON_HEART, 16.0, if cur_liked { 0xef4444 } else { p.muted })),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-shuffle")
                                                    .p(px(6.0))
                                                    .rounded(px(8.0))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(p.surface)))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.backend.update_snap(|sn| sn.shuffle = !sn.shuffle);
                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                        cx.notify();
                                                    }))
                                                    .child(icon(icons::ICON_SHUFFLE, 15.0, if self.snap.shuffle { p.accent } else { p.muted })),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-prev")
                                                    .p(px(6.0))
                                                    .rounded(px(8.0))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(p.surface)))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.backend.prev();
                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                        cx.notify();
                                                    }))
                                                    .child(icon(icons::ICON_SKIP_BACK, 17.0, p.ink)),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-play")
                                                    .w(px(36.0))
                                                    .h(px(36.0))
                                                    .rounded(px(18.0))
                                                    .bg(rgb(p.accent))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.backend.toggle_play();
                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                        cx.notify();
                                                    }))
                                                    .child(icon(
                                                        if self.snap.is_playing { icons::ICON_PAUSE } else { icons::ICON_PLAY },
                                                        16.0,
                                                        0xffffff,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-next")
                                                    .p(px(6.0))
                                                    .rounded(px(8.0))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(p.surface)))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.backend.next();
                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                        cx.notify();
                                                    }))
                                                    .child(icon(icons::ICON_SKIP_FORWARD, 17.0, p.ink)),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-repeat")
                                                    .p(px(6.0))
                                                    .rounded(px(8.0))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(p.surface)))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.backend.cycle_repeat();
                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                        cx.notify();
                                                    }))
                                                    .child(icon(repeat_icon, 15.0, repeat_col)),
                                            )
                                            .child(
                                                div()
                                                    .id("pb-dislike")
                                                    .p(px(6.0))
                                                    .rounded(px(8.0))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(p.surface)))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.backend.dislike_current();
                                                        this.snap = this.backend.snap.lock().unwrap().clone();
                                                        cx.notify();
                                                    }))
                                                    .child(icon(icons::ICON_THUMBS_DOWN, 15.0, p.muted)),
                                            ),
                                    )
                                    // Timeline
                                    .child(
                                        div()
                                            .w_full()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .w(px(36.0))
                                                    .flex_shrink_0()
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
                                                        cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                                            let bar_w = (win_w - 640.0).clamp(160.0, 440.0);
                                                            let bar_left = 340.0 + ((win_w - 640.0 - bar_w).max(0.0) / 2.0);
                                                            let x = f32::from(ev.position.x);
                                                            let frac = ((x - bar_left) / bar_w).clamp(0.0, 1.0) as f64;
                                                            this.backend.seek_fraction(frac);
                                                            this.snap = this.backend.snap.lock().unwrap().clone();
                                                            cx.notify();
                                                        }),
                                                    )
                                                    .child(
                                                        div()
                                                            .h_full()
                                                            .w(relative(prog_frac as f32))
                                                            .bg(rgb(p.accent)),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .w(px(36.0))
                                                    .flex_shrink_0()
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(p.muted))
                                                    .child(format_sec(self.snap.dur_secs)),
                                            ),
                                    ),
                            )
                            // Right Controls
                            .child(
                                div()
                                    .w(px(270.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_end()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .id("pb-eq")
                                            .px(px(9.0))
                                            .py(px(5.0))
                                            .rounded(px(99.0))
                                            .bg(if self.snap.eq_enabled { rgba(p.accent_soft) } else { rgb(p.surface) })
                                            .border_1()
                                            .border_color(if self.snap.eq_enabled { rgb(p.accent) } else { rgba(p.border) })
                                            .text_color(if self.snap.eq_enabled { rgb(p.accent) } else { rgb(p.ink) })
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::BOLD)
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.eq_open = !this.eq_open;
                                                cx.notify();
                                            }))
                                            .child(icon(icons::ICON_SLIDERS, 13.0, if self.snap.eq_enabled { p.accent } else { p.muted }))
                                            .child(qual_label),
                                    )
                                    .child(
                                        div()
                                            .id("pb-lyrics")
                                            .p(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(if self.fullscreen_open { rgba(p.accent_soft) } else { rgba(0x00000000) })
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgb(p.surface)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.fullscreen_open = !this.fullscreen_open;
                                                cx.notify();
                                            }))
                                            .child(icon(icons::ICON_LYRICS, 15.0, if self.fullscreen_open { p.accent } else { p.muted })),
                                    )
                                    .child(
                                        div()
                                            .id("pb-queue")
                                            .p(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(if self.queue_open { rgba(p.accent_soft) } else { rgba(0x00000000) })
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgb(p.surface)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.queue_open = !this.queue_open;
                                                cx.notify();
                                            }))
                                            .child(icon(icons::ICON_LIST, 15.0, if self.queue_open { p.accent } else { p.muted })),
                                    )
                                    .child(
                                        div()
                                            .id("pb-mute")
                                            .p(px(6.0))
                                            .rounded(px(8.0))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgb(p.surface)))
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
                                            .child(icon(if self.muted { icons::ICON_VOLUME_X } else { icons::ICON_VOLUME }, 15.0, p.ink)),
                                    )
                                    .child(
                                        div()
                                            .id("pb-vol-bar")
                                            .w(px(76.0))
                                            .h(px(6.0))
                                            .rounded(px(3.0))
                                            .bg(rgb(p.surface))
                                            .overflow_hidden()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                                    let bar_right = win_w - 28.0;
                                                    let bar_left = bar_right - 76.0;
                                                    let x = f32::from(ev.position.x);
                                                    let frac = ((x - bar_left) / 76.0).clamp(0.0, 1.0);
                                                    this.muted = false;
                                                    this.backend.set_volume(frac);
                                                    this.snap = this.backend.snap.lock().unwrap().clone();
                                                    cx.notify();
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(relative(vol_frac))
                                                    .bg(rgb(p.accent)),
                                            ),
                                    ),
                            ),
                    ),
            )
            // Modals / Overlays
            .when(self.fullscreen_open, |el| el.child(self.render_fullscreen(&p, cx)))
            .when(self.eq_open, |el| el.child(self.render_eq_modal(&p, cx)))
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
