use crate::models::TrackSource;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AirTheme {
    Adaptive,
    Obsidian,
    Light,
    Cobalt,
    Sakura,
    Emerald,
}

impl AirTheme {
    pub const ALL: [AirTheme; 6] = [
        AirTheme::Adaptive,
        AirTheme::Obsidian,
        AirTheme::Light,
        AirTheme::Cobalt,
        AirTheme::Sakura,
        AirTheme::Emerald,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AirTheme::Adaptive => "Адаптивная",
            AirTheme::Obsidian => "Обсидиан",
            AirTheme::Light => "Светлая",
            AirTheme::Cobalt => "Кобальт",
            AirTheme::Sakura => "Сакура",
            AirTheme::Emerald => "Изумруд",
        }
    }

    pub fn next(self) -> Self {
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

pub struct ThemeColors {
    pub bg: u32,
    pub sidebar: u32,
    pub topbar: u32,
    pub surface: u32,
    pub surface_hover: u32,
    pub card: u32,
    pub wave_hero_bg: u32,
    pub border: u32,
    pub ink: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_soft: u32,
    pub player_bg: u32,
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

pub fn theme_palette(theme: AirTheme, accent_a: [u8; 3]) -> ThemeColors {
    match theme {
        AirTheme::Adaptive => {
            let acc = rgb_u32(accent_a);
            ThemeColors {
                bg: blend_dark(accent_a, 0.13, 6),
                sidebar: blend_dark(accent_a, 0.09, 9),
                topbar: blend_dark(accent_a, 0.08, 9),
                surface: blend_dark(accent_a, 0.16, 15),
                surface_hover: blend_dark(accent_a, 0.24, 22),
                card: blend_dark(accent_a, 0.14, 12),
                wave_hero_bg: blend_dark(accent_a, 0.22, 14),
                border: 0xffffff1c,
                ink: 0xf7f7fa,
                muted: 0x9ea2b6,
                accent: acc,
                accent_soft: (acc << 8) | 0x38,
                player_bg: blend_dark(accent_a, 0.13, 11),
            }
        }
        AirTheme::Obsidian => ThemeColors {
            bg: 0x050508,
            sidebar: 0x0a0a0f,
            topbar: 0x0a0a0f,
            surface: 0x13131a,
            surface_hover: 0x1c1c26,
            card: 0x0f0f15,
            wave_hero_bg: 0x12131d,
            border: 0xffffff17,
            ink: 0xf7f7fa,
            muted: 0x94949e,
            accent: 0x6c86ff,
            accent_soft: 0x6c86ff30,
            player_bg: 0x0e0e15,
        },
        AirTheme::Light => ThemeColors {
            bg: 0xf6f5f4,
            sidebar: 0xedecef,
            topbar: 0xf6f5f4,
            surface: 0xffffff,
            surface_hover: 0xe6e7ef,
            card: 0xffffff,
            wave_hero_bg: 0xffffff,
            border: 0x1717281e,
            ink: 0x131316,
            muted: 0x69696f,
            accent: 0x162cff,
            accent_soft: 0x162cff1e,
            player_bg: 0xffffff,
        },
        AirTheme::Cobalt => ThemeColors {
            bg: 0x050814,
            sidebar: 0x080d1e,
            topbar: 0x080d1e,
            surface: 0x0e152e,
            surface_hover: 0x152042,
            card: 0x0a1024,
            wave_hero_bg: 0x0d1530,
            border: 0x82a5ff29,
            ink: 0xf4f7ff,
            muted: 0x8ea0c8,
            accent: 0x4d7dff,
            accent_soft: 0x4d7dff33,
            player_bg: 0x090f22,
        },
        AirTheme::Sakura => ThemeColors {
            bg: 0x0b060d,
            sidebar: 0x110914,
            topbar: 0x110914,
            surface: 0x1b1020,
            surface_hover: 0x26162e,
            card: 0x140c18,
            wave_hero_bg: 0x1c1022,
            border: 0xff96d226,
            ink: 0xfdf5fb,
            muted: 0xb898b0,
            accent: 0xec4899,
            accent_soft: 0xec489933,
            player_bg: 0x120a16,
        },
        AirTheme::Emerald => ThemeColors {
            bg: 0x040c09,
            sidebar: 0x07120d,
            topbar: 0x07120d,
            surface: 0x0e2119,
            surface_hover: 0x142d23,
            card: 0x091712,
            wave_hero_bg: 0x0c1e17,
            border: 0x34d39929,
            ink: 0xf2fbf7,
            muted: 0x86b39f,
            accent: 0x10b981,
            accent_soft: 0x10b98133,
            player_bg: 0x08150f,
        },
    }
}

pub fn badge_colors(source: &TrackSource) -> (u32, u32, u32, &'static str) {
    match source {
        TrackSource::Yandex => (0xfacc15, 0xfacc1520, 0xfacc1552, "ЯМ"),
        TrackSource::Spotify => (0x1db954, 0x1db95424, 0x1db95460, "SP"),
        TrackSource::Soundcloud => (0xfb923c, 0xfb923c20, 0xfb923c58, "SC"),
        TrackSource::Youtube => (0xff4455, 0xff003324, 0xff003360, "YT"),
        TrackSource::Vk => (0x4c9aff, 0x0077ff28, 0x0077ff66, "VK"),
    }
}
