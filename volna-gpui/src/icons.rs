use gpui::{IntoElement, Styled, px, rgb, svg};

pub const ICON_SEARCH: &[u8] = include_bytes!("../assets/icons/search.svg");
pub const ICON_HOME: &[u8] = include_bytes!("../assets/icons/home.svg");
pub const ICON_USERS: &[u8] = include_bytes!("../assets/icons/users.svg");
pub const ICON_LIBRARY: &[u8] = include_bytes!("../assets/icons/library.svg");
pub const ICON_HEART: &[u8] = include_bytes!("../assets/icons/heart.svg");
pub const ICON_THUMBS_DOWN: &[u8] = include_bytes!("../assets/icons/thumbs-down.svg");
pub const ICON_PLAY: &[u8] = include_bytes!("../assets/icons/play.svg");
pub const ICON_PAUSE: &[u8] = include_bytes!("../assets/icons/pause.svg");
pub const ICON_SKIP_BACK: &[u8] = include_bytes!("../assets/icons/skip-back.svg");
pub const ICON_SKIP_FORWARD: &[u8] = include_bytes!("../assets/icons/skip-forward.svg");
pub const ICON_SHUFFLE: &[u8] = include_bytes!("../assets/icons/shuffle.svg");
pub const ICON_REPEAT: &[u8] = include_bytes!("../assets/icons/repeat.svg");
pub const ICON_REPEAT_1: &[u8] = include_bytes!("../assets/icons/repeat-1.svg");
pub const ICON_VOLUME: &[u8] = include_bytes!("../assets/icons/volume-2.svg");
pub const ICON_VOLUME_X: &[u8] = include_bytes!("../assets/icons/volume-x.svg");
pub const ICON_LIST: &[u8] = include_bytes!("../assets/icons/list-ordered.svg");
pub const ICON_SLIDERS: &[u8] = include_bytes!("../assets/icons/sliders-horizontal.svg");
pub const ICON_SETTINGS: &[u8] = include_bytes!("../assets/icons/settings.svg");
pub const ICON_REFRESH: &[u8] = include_bytes!("../assets/icons/refresh-cw.svg");
pub const ICON_CHEVRON_LEFT: &[u8] = include_bytes!("../assets/icons/chevron-left.svg");
pub const ICON_CHEVRON_RIGHT: &[u8] = include_bytes!("../assets/icons/chevron-right.svg");
pub const ICON_LYRICS: &[u8] = include_bytes!("../assets/icons/align-left.svg");
pub const ICON_X: &[u8] = include_bytes!("../assets/icons/x.svg");
pub const ICON_PALETTE: &[u8] = include_bytes!("../assets/icons/palette.svg");
pub const ICON_DISC: &[u8] = include_bytes!("../assets/icons/disc.svg");

pub fn icon(data: &'static [u8], sz: f32, color: u32) -> impl IntoElement {
    svg()
        .data(data)
        .size(px(sz))
        .flex_shrink_0()
        .text_color(rgb(color))
}
