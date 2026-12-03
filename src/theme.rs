use serde::{Deserialize, Serialize};

pub type Rgb = (u8, u8, u8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub f32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeName {
    #[default]
    Aurora,
    Ocean,
    Forest,
    Ember,
    Violet,
    Black,
    Graphite,
    Light,
    SystemDark,
    SystemLight,
}

pub struct Theme {
    pub name: ThemeName,
    pub label: &'static str,
    pub from: Rgb,
    pub to: Rgb,
    pub base: Rgb,
    pub terminal_bg: Rgb,
    pub fg: Rgb,
    pub cursor: Rgb,
    pub palette: [Rgb; 16],
    pub fg_palette: [Rgb; 16],
    pub selection: Rgba,
    pub toolbar_bg: Rgb,
    pub tabbar_bg: Rgb,
    pub status_bg: Rgb,
    pub panel_bg: Rgb,
    pub ui_fg: Rgb,
    pub ui_dim: Rgb,
    pub ui_border: Rgba,
    pub active_tab: Rgba,
    pub inactive_tab: Rgba,
    pub search_hit: Rgba,
    pub search_current: Rgba,
    pub accent: Rgb,
}

const DARK_PALETTE: [Rgb; 16] = [
    (0x1b, 0x24, 0x33),
    (0xff, 0x7e, 0x8c),
    (0x79, 0xe3, 0xb5),
    (0xf2, 0xd5, 0x7c),
    (0x88, 0xa9, 0xff),
    (0xc8, 0xa5, 0xff),
    (0x79, 0xe8, 0xf7),
    (0xdb, 0xe4, 0xf2),
    (0x5e, 0x6b, 0x80),
    (0xff, 0xa3, 0xab),
    (0xa4, 0xf2, 0xce),
    (0xff, 0xe9, 0xa8),
    (0xae, 0xc3, 0xff),
    (0xdd, 0xc4, 0xff),
    (0xa9, 0xf5, 0xff),
    (0xff, 0xff, 0xff),
];

const LIGHT_PALETTE: [Rgb; 16] = [
    (0x28, 0x30, 0x3f),
    (0xbd, 0x35, 0x48),
    (0x16, 0x74, 0x57),
    (0x8a, 0x61, 0x00),
    (0x2f, 0x5b, 0xc7),
    (0x74, 0x40, 0xc8),
    (0x0a, 0x72, 0x85),
    (0xe6, 0xe6, 0xe0),
    (0x6a, 0x74, 0x85),
    (0xd9, 0x4a, 0x5c),
    (0x1d, 0x8e, 0x6a),
    (0xa7, 0x7c, 0x0c),
    (0x42, 0x6f, 0xdb),
    (0x8d, 0x58, 0xdf),
    (0x0f, 0x87, 0x9c),
    (0xff, 0xff, 0xff),
];

/// Foreground text palette for the System themes. macOS Terminal renders text
/// colors lighter than the corresponding background colors for contrast.
const SYSTEM_FG_PALETTE: [Rgb; 16] = [
    (0x00, 0x00, 0x00),
    (0xc1, 0x35, 0x27),
    (0x37, 0xbb, 0x2b),
    (0xb0, 0xae, 0x1c),
    (0x56, 0x50, 0xd8),
    (0xd3, 0x3b, 0xd2),
    (0x30, 0xbc, 0xc8),
    (0xd4, 0xd4, 0xd5),
    (0x85, 0x85, 0x85),
    (0xf6, 0x37, 0x19),
    (0x37, 0xe5, 0x1d),
    (0xec, 0xeb, 0x29),
    (0x5d, 0x39, 0xff),
    (0xf6, 0x3f, 0xf4),
    (0x35, 0xf0, 0xee),
    (0xeb, 0xeb, 0xeb),
];

/// macOS Terminal "Basic" palette, reverse-converted from the rendered P3 output.
const SYSTEM_PALETTE: [Rgb; 16] = [
    (0x00, 0x00, 0x00),
    (0xa0, 0x0c, 0x00),
    (0x25, 0xa8, 0x19),
    (0x9f, 0x9e, 0x11),
    (0x00, 0x10, 0xb8),
    (0xb8, 0x1b, 0xb8),
    (0x1d, 0xab, 0xb8),
    (0xc3, 0xc3, 0xc4),
    (0x6c, 0x6c, 0x6c),
    (0xe9, 0x1e, 0x02),
    (0x30, 0xda, 0x22),
    (0xe8, 0xe6, 0x2b),
    (0x00, 0x1b, 0xfe),
    (0xe8, 0x2c, 0xe7),
    (0x31, 0xe7, 0xe8),
    (0xe7, 0xe7, 0xe7),
];

impl Theme {
    pub fn all() -> [ThemeName; 10] {
        [
            ThemeName::Aurora,
            ThemeName::Ocean,
            ThemeName::Forest,
            ThemeName::Ember,
            ThemeName::Violet,
            ThemeName::Black,
            ThemeName::Graphite,
            ThemeName::Light,
            ThemeName::SystemDark,
            ThemeName::SystemLight,
        ]
    }

    pub fn get(name: ThemeName) -> Self {
        let (label, from, to, base, terminal_bg) = match name {
            ThemeName::Aurora => (
                "极光",
                (0xa8, 0x55, 0xf7),
                (0x22, 0xd3, 0xee),
                (0x19, 0x1b, 0x23),
                (0x08, 0x06, 0x0f),
            ),
            ThemeName::Ocean => (
                "深海",
                (0x38, 0xbd, 0xf8),
                (0x2d, 0xd4, 0xbf),
                (0x0f, 0x18, 0x22),
                (0x05, 0x12, 0x1b),
            ),
            ThemeName::Forest => (
                "森林",
                (0x4a, 0xde, 0x80),
                (0x2d, 0xd4, 0xbf),
                (0x10, 0x1a, 0x14),
                (0x07, 0x13, 0x0c),
            ),
            ThemeName::Ember => (
                "熔岩",
                (0xfb, 0x92, 0x3c),
                (0xf4, 0x3f, 0x5e),
                (0x1a, 0x12, 0x10),
                (0x15, 0x0b, 0x08),
            ),
            ThemeName::Violet => (
                "紫罗兰",
                (0xc0, 0x84, 0xfc),
                (0xf4, 0x72, 0xb6),
                (0x1b, 0x14, 0x23),
                (0x12, 0x0a, 0x19),
            ),
            ThemeName::Black => (
                "纯黑",
                (0x8e, 0x8e, 0x96),
                (0x2b, 0x2b, 0x30),
                (0x08, 0x08, 0x08),
                (0x05, 0x05, 0x05),
            ),
            ThemeName::Graphite => (
                "黑灰",
                (0xa1, 0xa1, 0xaa),
                (0x3f, 0x3f, 0x46),
                (0x24, 0x24, 0x24),
                (0x15, 0x15, 0x17),
            ),
            ThemeName::Light => (
                "明亮",
                (0x7c, 0x3a, 0xed),
                (0x08, 0x91, 0xb2),
                (0xf3, 0xf4, 0xf6),
                (0xfb, 0xfa, 0xf6),
            ),
            ThemeName::SystemDark => (
                "系统深色",
                (0x0a, 0x84, 0xff),
                (0x64, 0xd2, 0xff),
                (0x1c, 0x1c, 0x1e),
                (0x1e, 0x1e, 0x1e),
            ),
            ThemeName::SystemLight => (
                "系统浅色",
                (0x00, 0x7a, 0xff),
                (0x00, 0xc7, 0xbe),
                (0xf2, 0xf2, 0xf7),
                (0xff, 0xff, 0xff),
            ),
        };
        let light = matches!(name, ThemeName::Light | ThemeName::SystemLight);
        let ui_fg = if light {
            (0x1b, 0x22, 0x30)
        } else {
            (0xdf, 0xe6, 0xf2)
        };
        let ui_dim = if light {
            (0x6a, 0x74, 0x85)
        } else {
            (0x8c, 0x98, 0xad)
        };
        let toolbar_bg = if light {
            mix(base, (255, 255, 255), 0.55)
        } else {
            mix(base, (255, 255, 255), 0.05)
        };
        let tabbar_bg = if light {
            mix(base, (0, 0, 0), 0.045)
        } else {
            mix(base, (0, 0, 0), 0.22)
        };
        let status_bg = if light {
            mix(base, (0, 0, 0), 0.07)
        } else {
            mix(base, (0, 0, 0), 0.30)
        };
        let panel_bg = if light {
            mix(base, (255, 255, 255), 0.75)
        } else {
            mix(base, (255, 255, 255), 0.07)
        };
        let ui_border = if light {
            Rgba(0, 0, 0, 0.10)
        } else {
            Rgba(255, 255, 255, 0.09)
        };
        let selection_alpha = if light { 0.20 } else { 0.28 };
        let fg = match name {
            ThemeName::SystemDark => (0xff, 0xff, 0xff),
            ThemeName::SystemLight => (0x00, 0x00, 0x00),
            _ if light => (0x1b, 0x22, 0x30),
            _ => (0xd9, 0xe3, 0xf2),
        };
        let cursor = match name {
            ThemeName::SystemDark => (0x8b, 0x8b, 0x8b),
            _ => from,
        };
        let palette = match name {
            ThemeName::SystemDark | ThemeName::SystemLight => SYSTEM_PALETTE,
            _ if light => LIGHT_PALETTE,
            _ => DARK_PALETTE,
        };
        let fg_palette = match name {
            ThemeName::SystemDark | ThemeName::SystemLight => SYSTEM_FG_PALETTE,
            _ => palette,
        };

        Self {
            name,
            label,
            from,
            to,
            base,
            terminal_bg,
            fg,
            cursor,
            palette,
            fg_palette,
            selection: rgba(from, selection_alpha),
            toolbar_bg,
            tabbar_bg,
            status_bg,
            panel_bg,
            ui_fg,
            ui_dim,
            ui_border,
            active_tab: rgba(from, if light { 0.14 } else { 0.20 }),
            inactive_tab: if light {
                Rgba(0, 0, 0, 0.03)
            } else {
                Rgba(255, 255, 255, 0.03)
            },
            search_hit: rgba((0xf2, 0xd5, 0x7c), 0.35),
            search_current: rgba((0xfb, 0x92, 0x3c), 0.60),
            accent: from,
        }
    }
}

pub fn rgba((r, g, b): Rgb, a: f32) -> Rgba {
    Rgba(r, g, b, a)
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_names_roundtrip_through_json() {
        for name in Theme::all() {
            let value = serde_json::to_value(name).expect("serialize theme");
            let parsed: ThemeName = serde_json::from_value(value).expect("deserialize theme");
            assert_eq!(name, parsed);
        }
    }
}
