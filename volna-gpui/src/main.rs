use gpui::{
    App, Bounds, Context, ElementId, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, rgb, rgba, size,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Wave,
    Search,
    Collection,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Platform {
    Yandex,
    Spotify,
    SoundCloud,
    Youtube,
    Vk,
}

impl Platform {
    fn badge(self) -> &'static str {
        match self {
            Platform::Yandex => "ЯМ",
            Platform::Spotify => "SP",
            Platform::SoundCloud => "SC",
            Platform::Youtube => "YT",
            Platform::Vk => "VK",
        }
    }

    fn color(self) -> u32 {
        match self {
            Platform::Yandex => 0xffcc00,
            Platform::Spotify => 0x1ed760,
            Platform::SoundCloud => 0xff6a2a,
            Platform::Youtube => 0xff3b3b,
            Platform::Vk => 0x3b82f6,
        }
    }
}

#[derive(Clone)]
struct Track {
    title: &'static str,
    artist: &'static str,
    duration: &'static str,
    platform: Platform,
    cover_hex: u32,
    genre: &'static str,
}

struct Palette {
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
}

impl Palette {
    fn dark() -> Self {
        Self {
            bg: 0x090a0f,
            sidebar: 0x0d0f17,
            surface: 0x131622,
            surface_hover: 0x1b2032,
            card: 0x111420,
            border: 0xffffff14,
            ink: 0xf4f5fa,
            muted: 0x8e93a8,
            accent: 0x6c86ff,
            accent_soft: 0x6c86ff2e,
            player_bg: 0x0d0f18,
        }
    }

    fn light() -> Self {
        Self {
            bg: 0xf5f5f7,
            sidebar: 0xebedf2,
            surface: 0xffffff,
            surface_hover: 0xe6e9f2,
            card: 0xffffff,
            border: 0x1416221a,
            ink: 0x13141a,
            muted: 0x65697a,
            accent: 0x2f54ff,
            accent_soft: 0x2f54ff1f,
            player_bg: 0xffffff,
        }
    }
}

struct VolnaApp {
    tab: Tab,
    dark: bool,
    playing: bool,
    liked: bool,
    disliked: bool,
    muted: bool,
    volume: u8,
    quality_idx: usize,
    mood_idx: usize,
    search_filter_idx: usize,
    current_idx: usize,
    tracks: Vec<Track>,
}

impl VolnaApp {
    fn new() -> Self {
        let tracks = vec![
            Track { title: "тебя", artist: "sutra, УОНИТ", duration: "3:00", platform: Platform::Yandex, cover_hex: 0x3b5b6b, genre: "Фонк" },
            Track { title: "Midnight Drive", artist: "Kaito Shoma", duration: "2:44", platform: Platform::Spotify, cover_hex: 0x1b4332, genre: "Фонк" },
            Track { title: "Северное сияние", artist: "SALUKI", duration: "3:18", platform: Platform::Yandex, cover_hex: 0x4a2c6b, genre: "Хип-хоп" },
            Track { title: "Neon Drift", artist: "LXST CXNTURY", duration: "2:52", platform: Platform::SoundCloud, cover_hex: 0x7c2d12, genre: "Фонк" },
            Track { title: "Blinding Lights", artist: "The Weeknd", duration: "3:20", platform: Platform::Spotify, cover_hex: 0x991b1b, genre: "Поп" },
            Track { title: "Ночной проспект", artist: "Платина", duration: "2:35", platform: Platform::Vk, cover_hex: 0x1e3a8a, genre: "Хип-хоп" },
            Track { title: "Starfall", artist: "Øneheart", duration: "2:12", platform: Platform::SoundCloud, cover_hex: 0x312e81, genre: "Эмбиент" },
            Track { title: "Override", artist: "KSLV Noh", duration: "2:28", platform: Platform::Youtube, cover_hex: 0x701a75, genre: "Фонк" },
            Track { title: "Где нас нет", artist: "Oxxxymiron", duration: "4:24", platform: Platform::Yandex, cover_hex: 0x374151, genre: "Хип-хоп" },
            Track { title: "After Dark", artist: "Mr.Kitty", duration: "4:17", platform: Platform::Spotify, cover_hex: 0x1f2937, genre: "Синтвейв" },
            Track { title: "Рассвет", artist: "Три дня дождя", duration: "3:05", platform: Platform::Vk, cover_hex: 0x581c87, genre: "Рок" },
            Track { title: "Cyberia", artist: "Sewerslvt", duration: "3:41", platform: Platform::Youtube, cover_hex: 0x831843, genre: "Брейккор" },
        ];
        Self {
            tab: Tab::Wave,
            dark: true,
            playing: true,
            liked: false,
            disliked: false,
            muted: false,
            volume: 78,
            quality_idx: 0,
            mood_idx: 0,
            search_filter_idx: 0,
            current_idx: 0,
            tracks,
        }
    }

    fn palette(&self) -> Palette {
        if self.dark { Palette::dark() } else { Palette::light() }
    }

    fn next_track(&mut self) {
        self.current_idx = (self.current_idx + 1) % self.tracks.len();
        self.playing = true;
        self.liked = false;
        self.disliked = false;
    }

    fn prev_track(&mut self) {
        self.current_idx = if self.current_idx == 0 {
            self.tracks.len() - 1
        } else {
            self.current_idx - 1
        };
        self.playing = true;
        self.liked = false;
        self.disliked = false;
    }
}

impl Render for VolnaApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let current = &self.tracks[self.current_idx];

        let nav_items: [(Tab, &'static str); 4] = [
            (Tab::Wave, "Моя волна"),
            (Tab::Search, "Поиск"),
            (Tab::Collection, "Коллекция"),
            (Tab::Settings, "Настройки"),
        ];

        let moods = ["Моя волна", "Бодрая", "Спокойная", "Весёлая", "Грустная", "Фонк"];
        let filters = ["Все", "Фонк", "Хип-хоп", "Поп", "Синтвейв", "Рок"];
        let qualities = ["Lossless FLAC", "Высокое 320 kbps", "Экономия 128 kbps"];

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(p.bg))
            .text_color(rgb(p.ink))
            .child(
                // Top workspace: Sidebar + Main View
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .child(
                        // Sidebar
                        div()
                            .w(px(224.0))
                            .h_full()
                            .bg(rgb(p.sidebar))
                            .border_r_1()
                            .border_color(rgba(p.border))
                            .p(px(16.0))
                            .flex()
                            .flex_col()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(16.0))
                                    .child(
                                        // Brand
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .child(
                                                        div()
                                                            .w(px(30.0))
                                                            .h(px(30.0))
                                                            .rounded(px(9.0))
                                                            .bg(rgb(p.accent))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .text_color(rgb(0xffffff))
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .child("V"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(18.0))
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .child("Volna"),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .px(px(7.0))
                                                    .py(px(2.0))
                                                    .rounded(px(6.0))
                                                    .bg(rgba(p.accent_soft))
                                                    .text_color(rgb(p.accent))
                                                    .text_size(px(10.0))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .child("GPUI"),
                                            ),
                                    )
                                    // Navigation
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(6.0))
                                            .children(nav_items.into_iter().map(|(tab, label)| {
                                                let active = self.tab == tab;
                                                div()
                                                    .id(ElementId::Name(SharedString::from(label)))
                                                    .px(px(12.0))
                                                    .py(px(9.0))
                                                    .rounded(px(10.0))
                                                    .cursor_pointer()
                                                    .bg(if active { rgba(p.accent_soft) } else { rgba(0x00000000) })
                                                    .text_color(if active { rgb(p.accent) } else { rgb(p.muted) })
                                                    .font_weight(if active { gpui::FontWeight::BOLD } else { gpui::FontWeight::MEDIUM })
                                                    .text_size(px(13.5))
                                                    .hover(|s| s.bg(rgb(p.surface_hover)))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.tab = tab;
                                                        cx.notify();
                                                    }))
                                                    .child(label)
                                            })),
                                    ),
                            )
                            // Connected platforms footer
                            .child(
                                div()
                                    .p(px(12.0))
                                    .rounded(px(12.0))
                                    .bg(rgb(p.surface))
                                    .border_1()
                                    .border_color(rgba(p.border))
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(p.muted))
                                            .child("ПЛОЩАДКИ"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(6.0))
                                            .children([
                                                Platform::Yandex,
                                                Platform::Spotify,
                                                Platform::SoundCloud,
                                                Platform::Youtube,
                                                Platform::Vk,
                                            ].into_iter().map(|pl| {
                                                div()
                                                    .px(px(7.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .bg(rgb(pl.color()))
                                                    .text_color(rgb(0x0b0c10))
                                                    .text_size(px(10.0))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .child(pl.badge())
                                            })),
                                    ),
                            ),
                    )
                    // Main content area
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .p(px(24.0))
                            .flex()
                            .flex_col()
                            .gap(px(18.0))
                            .overflow_hidden()
                            .when(self.tab == Tab::Wave, |el| {
                                el.child(
                                    // Hero Wave Banner
                                    div()
                                        .w_full()
                                        .p(px(22.0))
                                        .rounded(px(18.0))
                                        .bg(rgb(p.card))
                                        .border_1()
                                        .border_color(rgba(p.border))
                                        .flex()
                                        .flex_col()
                                        .gap(px(16.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(4.0))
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
                                                                .child(format!(
                                                                    "Настроение: {} • Нативный рендер DirectX (без WebView)",
                                                                    moods[self.mood_idx]
                                                                )),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .id("hero-play")
                                                        .w(px(52.0))
                                                        .h(px(52.0))
                                                        .rounded(px(26.0))
                                                        .bg(rgb(p.accent))
                                                        .text_color(rgb(0xffffff))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_size(px(15.0))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.playing = !this.playing;
                                                            cx.notify();
                                                        }))
                                                        .child(if self.playing { "II" } else { ">" }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(8.0))
                                                .children(moods.iter().enumerate().map(|(idx, m)| {
                                                    let active = self.mood_idx == idx;
                                                    div()
                                                        .id(ElementId::Name(SharedString::from(format!("mood-{idx}"))))
                                                        .px(px(12.0))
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
                                                            cx.notify();
                                                        }))
                                                        .child(*m)
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(rgb(p.muted))
                                        .child("Очередь волны"),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_h_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .children(self.tracks.iter().enumerate().map(|(idx, t)| {
                                            let is_cur = idx == self.current_idx;
                                            div()
                                                .id(ElementId::Name(SharedString::from(format!("trk-{idx}"))))
                                                .px(px(12.0))
                                                .py(px(8.0))
                                                .rounded(px(11.0))
                                                .bg(if is_cur { rgba(p.accent_soft) } else { rgb(p.card) })
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgb(p.surface_hover)))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.current_idx = idx;
                                                    this.playing = true;
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(12.0))
                                                        .child(
                                                            div()
                                                                .w(px(34.0))
                                                                .h(px(34.0))
                                                                .rounded(px(8.0))
                                                                .bg(rgb(t.cover_hex)),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .child(
                                                                    div()
                                                                        .text_size(px(13.0))
                                                                        .font_weight(gpui::FontWeight::BOLD)
                                                                        .text_color(if is_cur { rgb(p.accent) } else { rgb(p.ink) })
                                                                        .child(t.title),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_size(px(11.5))
                                                                        .text_color(rgb(p.muted))
                                                                        .child(t.artist),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(10.0))
                                                        .child(
                                                            div()
                                                                .px(px(6.0))
                                                                .py(px(2.0))
                                                                .rounded(px(5.0))
                                                                .bg(rgb(t.platform.color()))
                                                                .text_color(rgb(0x0b0c10))
                                                                .text_size(px(10.0))
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .child(t.platform.badge()),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(12.0))
                                                                .text_color(rgb(p.muted))
                                                                .child(t.duration),
                                                        ),
                                                )
                                        })),
                                )
                            })
                            .when(self.tab == Tab::Search, |el| {
                                let chosen_genre = filters[self.search_filter_idx];
                                el.child(
                                    div()
                                        .text_size(px(22.0))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .child("Поиск по жанрам и площадкам"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap(px(8.0))
                                        .children(filters.iter().enumerate().map(|(idx, f)| {
                                            let active = self.search_filter_idx == idx;
                                            div()
                                                .id(ElementId::Name(SharedString::from(format!("flt-{idx}"))))
                                                .px(px(13.0))
                                                .py(px(7.0))
                                                .rounded(px(99.0))
                                                .cursor_pointer()
                                                .bg(if active { rgb(p.accent) } else { rgb(p.card) })
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .text_color(if active { rgb(0xffffff) } else { rgb(p.ink) })
                                                .text_size(px(12.5))
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.search_filter_idx = idx;
                                                    cx.notify();
                                                }))
                                                .child(*f)
                                        })),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .children(
                                            self.tracks
                                                .iter()
                                                .enumerate()
                                                .filter(|(_, t)| chosen_genre == "Все" || t.genre == chosen_genre)
                                                .map(|(idx, t)| {
                                                    div()
                                                        .id(ElementId::Name(SharedString::from(format!("srch-{idx}"))))
                                                        .px(px(12.0))
                                                        .py(px(9.0))
                                                        .rounded(px(11.0))
                                                        .bg(rgb(p.card))
                                                        .border_1()
                                                        .border_color(rgba(p.border))
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(rgb(p.surface_hover)))
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.current_idx = idx;
                                                            this.playing = true;
                                                            cx.notify();
                                                        }))
                                                        .child(format!("{} — {} ({})", t.title, t.artist, t.genre))
                                                        .child(
                                                            div()
                                                                .text_size(px(11.5))
                                                                .text_color(rgb(p.muted))
                                                                .child(t.duration),
                                                        )
                                                }),
                                        ),
                                )
                            })
                            .when(self.tab == Tab::Collection, |el| {
                                el.child(
                                    div()
                                        .text_size(px(22.0))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .child("Моя коллекция"),
                                )
                                .child(
                                    div()
                                        .grid()
                                        .grid_cols(3)
                                        .gap(px(12.0))
                                        .children([
                                            ("Яндекс Музыка", "250 лайков", 0xffcc00),
                                            ("Spotify", "184 лайка", 0x1ed760),
                                            ("SoundCloud", "92 лайка", 0xff6a2a),
                                            ("YouTube Music", "64 лайка", 0xff3b3b),
                                            ("VK Музыка", "310 лайков", 0x3b82f6),
                                            ("Локальные FLAC", "48 треков", 0x6c86ff),
                                        ].into_iter().map(|(name, sub, col)| {
                                            div()
                                                .p(px(16.0))
                                                .rounded(px(14.0))
                                                .bg(rgb(p.card))
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .flex()
                                                .flex_col()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .w(px(12.0))
                                                        .h(px(12.0))
                                                        .rounded(px(6.0))
                                                        .bg(rgb(col)),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(14.0))
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .child(name),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(12.0))
                                                        .text_color(rgb(p.muted))
                                                        .child(sub),
                                                )
                                        })),
                                )
                            })
                            .when(self.tab == Tab::Settings, |el| {
                                el.child(
                                    div()
                                        .text_size(px(22.0))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .child("Настройки GPUI"),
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
                                                .child(div().font_weight(gpui::FontWeight::BOLD).child("Тема оформления"))
                                                .child(div().text_size(px(12.0)).text_color(rgb(p.muted)).child("Мгновенное переключение без WebView2")),
                                        )
                                        .child(
                                            div()
                                                .id("theme-toggle")
                                                .px(px(14.0))
                                                .py(px(8.0))
                                                .rounded(px(10.0))
                                                .bg(rgb(p.accent))
                                                .text_color(rgb(0xffffff))
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_size(px(12.5))
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.dark = !this.dark;
                                                    cx.notify();
                                                }))
                                                .child(if self.dark { "Тёмная" } else { "Светлая" }),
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
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(3.0))
                                                .child(div().font_weight(gpui::FontWeight::BOLD).child("Качество аудио"))
                                                .child(div().text_size(px(12.0)).text_color(rgb(p.muted)).child(qualities[self.quality_idx])),
                                        )
                                        .child(
                                            div()
                                                .id("qual-toggle")
                                                .px(px(14.0))
                                                .py(px(8.0))
                                                .rounded(px(10.0))
                                                .bg(rgb(p.surface_hover))
                                                .border_1()
                                                .border_color(rgba(p.border))
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_size(px(12.5))
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.quality_idx = (this.quality_idx + 1) % 3;
                                                    cx.notify();
                                                }))
                                                .child("Сменить"),
                                        ),
                                )
                            }),
                    ),
            )
            // Bottom Player Bar
            .child(
                div()
                    .h(px(78.0))
                    .w_full()
                    .bg(rgb(p.player_bg))
                    .border_t_1()
                    .border_color(rgba(p.border))
                    .px(px(20.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        // Track Info
                        div()
                            .w(px(280.0))
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .w(px(46.0))
                                    .h(px(46.0))
                                    .rounded(px(10.0))
                                    .bg(rgb(current.cover_hex)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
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
                                                    .child(current.title),
                                            )
                                            .child(
                                                div()
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(4.0))
                                                    .bg(rgb(current.platform.color()))
                                                    .text_color(rgb(0x0b0c10))
                                                    .text_size(px(9.5))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .child(current.platform.badge()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(rgb(p.muted))
                                            .child(current.artist),
                                    ),
                            ),
                    )
                    // Center controls
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("btn-like")
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .cursor_pointer()
                                    .bg(if self.liked { rgb(0xef4444) } else { rgb(p.surface) })
                                    .text_color(if self.liked { rgb(0xffffff) } else { rgb(p.muted) })
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.liked = !this.liked;
                                        if this.liked { this.disliked = false; }
                                        cx.notify();
                                    }))
                                    .child("♥"),
                            )
                            .child(
                                div()
                                    .id("btn-prev")
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .cursor_pointer()
                                    .bg(rgb(p.surface))
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.prev_track();
                                        cx.notify();
                                    }))
                                    .child("<<"),
                            )
                            .child(
                                div()
                                    .id("btn-play")
                                    .w(px(40.0))
                                    .h(px(40.0))
                                    .rounded(px(20.0))
                                    .bg(rgb(p.accent))
                                    .text_color(rgb(0xffffff))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.playing = !this.playing;
                                        cx.notify();
                                    }))
                                    .child(if self.playing { "II" } else { ">" }),
                            )
                            .child(
                                div()
                                    .id("btn-next")
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .cursor_pointer()
                                    .bg(rgb(p.surface))
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.next_track();
                                        cx.notify();
                                    }))
                                    .child(">>"),
                            )
                            .child(
                                div()
                                    .id("btn-dislike")
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .cursor_pointer()
                                    .bg(if self.disliked { rgb(0x4b5563) } else { rgb(p.surface) })
                                    .text_color(if self.disliked { rgb(0xffffff) } else { rgb(p.muted) })
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.disliked = !this.disliked;
                                        if this.disliked { this.liked = false; }
                                        cx.notify();
                                    }))
                                    .child("✕"),
                            ),
                    )
                    // Right volume
                    .child(
                        div()
                            .w(px(220.0))
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("vol-mute")
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(p.surface))
                                    .text_size(px(11.5))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.muted = !this.muted;
                                        cx.notify();
                                    }))
                                    .child(if self.muted { "Mute" } else { "Vol" }),
                            )
                            .child(
                                div()
                                    .id("vol-down")
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(p.surface))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.volume = this.volume.saturating_sub(10);
                                        cx.notify();
                                    }))
                                    .child("-"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(format!("{}%", if self.muted { 0 } else { self.volume })),
                            )
                            .child(
                                div()
                                    .id("vol-up")
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(p.surface))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.volume = (this.volume + 10).min(100);
                                        this.muted = false;
                                        cx.notify();
                                    }))
                                    .child("+"),
                            ),
                    ),
            )
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1200.0), px(760.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| VolnaApp::new()),
        )
        .detach();
        cx.activate(true);
    });
}
