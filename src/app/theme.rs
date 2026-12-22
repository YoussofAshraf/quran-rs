//! Colours. On Omarchy the app takes the desktop theme's palette (read-only,
//! from `~/.local/state/omarchy/current/theme/colors.toml`); elsewhere it has
//! a plain dark and a plain light palette, following the system.

use iced::{Color, Theme};

use quran::storage::ThemeChoice;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub bg: Color,
    /// Panels and cards, a step off the background.
    pub surface: Color,
    /// The current ayah, hovered rows.
    pub selection: Color,
    pub fg: Color,
    pub muted: Color,
    pub accent: Color,
    pub red: Color,
    pub yellow: Color,
    pub green: Color,
    pub dark: bool,
}

impl Palette {
    pub const DARK: Palette = Palette {
        bg: rgb(0x17181c),
        surface: rgb(0x202227),
        selection: rgb(0x2c3038),
        fg: rgb(0xe4e4e2),
        muted: rgb(0x8b9099),
        accent: rgb(0x5fa38a),
        red: rgb(0xd06b64),
        yellow: rgb(0xd9a55b),
        green: rgb(0x7fb27b),
        dark: true,
    };

    pub const LIGHT: Palette = Palette {
        bg: rgb(0xfaf9f6),
        surface: rgb(0xf0eee8),
        selection: rgb(0xe2dfd5),
        fg: rgb(0x1d1d1b),
        muted: rgb(0x6b6b66),
        accent: rgb(0x2f7d62),
        red: rgb(0xb5483f),
        yellow: rgb(0x9a6210),
        green: rgb(0x4d7f4a),
        dark: false,
    };

    /// Lines and borders.
    pub fn line(&self) -> Color {
        mix(self.bg, self.fg, 0.14)
    }

    pub fn soft(&self, c: Color, a: f32) -> Color {
        Color { a, ..c }
    }

    pub fn theme(&self) -> Theme {
        Theme::custom(
            "Quran",
            iced::theme::Palette {
                background: self.bg,
                text: self.fg,
                primary: self.accent,
                success: self.green,
                warning: self.yellow,
                danger: self.red,
            },
        )
    }
}

const fn rgb(v: u32) -> Color {
    Color {
        r: ((v >> 16) & 0xff) as f32 / 255.0,
        g: ((v >> 8) & 0xff) as f32 / 255.0,
        b: (v & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
}

fn hex(s: &str) -> Option<Color> {
    let s = s.trim().trim_matches('"').trim_matches('\'');
    let s = s.strip_prefix('#')?;
    if s.len() != 6 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(rgb(u32::from_str_radix(s, 16).ok()?))
}

/// Reads a `colors.toml` of simple `key = "#rrggbb"` lines. Missing keys fall
/// back to the built-in palette of the same tone.
pub fn parse_colors(src: &str) -> Option<Palette> {
    let mut get = std::collections::HashMap::new();
    for line in src.lines().take(400) {
        let line = line.trim();
        if line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            get.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    let c = |k: &str| get.get(k).and_then(|v| hex(v));
    let bg = c("background")?;
    let fg = c("foreground")?;
    let dark = match get.get("mode").map(|m| m.trim_matches('"').to_string()) {
        Some(m) if m == "light" => false,
        Some(m) if m == "dark" => true,
        _ => luminance(bg) < 0.5,
    };
    let base = if dark { Palette::DARK } else { Palette::LIGHT };
    let surface = c("lighter_background").unwrap_or(mix(bg, fg, 0.05));
    Some(Palette {
        bg,
        surface,
        selection: c("selection")
            .or(c("selection_background"))
            .unwrap_or(mix(bg, fg, 0.12)),
        fg,
        muted: c("muted").or(c("color8")).unwrap_or(mix(bg, fg, 0.55)),
        accent: c("accent").or(c("color6")).unwrap_or(base.accent),
        red: c("red").or(c("color1")).unwrap_or(base.red),
        yellow: c("yellow").or(c("color3")).unwrap_or(base.yellow),
        green: c("green").or(c("color2")).unwrap_or(base.green),
        dark,
    })
}

fn luminance(c: Color) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

/// The Omarchy desktop palette, when there is one.
pub fn omarchy() -> Option<Palette> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let home = std::env::var_os("HOME")?;
    let path = std::path::Path::new(&home).join(".local/state/omarchy/current/theme/colors.toml");
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() > 64 * 1024 {
        return None;
    }
    parse_colors(&std::fs::read_to_string(path).ok()?)
}

/// The palette for a choice; `system_dark` is the system's tone when known.
pub fn palette(choice: ThemeChoice, system_dark: Option<bool>) -> Palette {
    match choice {
        ThemeChoice::Dark => Palette::DARK,
        ThemeChoice::Light => Palette::LIGHT,
        ThemeChoice::Auto => omarchy().unwrap_or(if system_dark.unwrap_or(true) {
            Palette::DARK
        } else {
            Palette::LIGHT
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_omarchy_colors() {
        let p = parse_colors(
            "accent = \"#329975\"\nforeground = \"#e7d5b9\"\nbackground = \"#130e07\"\n# comment\nmode = \"dark\"\n",
        )
        .unwrap();
        assert!(p.dark);
        assert_eq!(p.accent, rgb(0x329975));
        assert_eq!(p.bg, rgb(0x130e07));
        assert!(parse_colors("foreground = \"#fff\"").is_none());
    }
}
