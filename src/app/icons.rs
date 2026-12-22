//! Small line icons, drawn here and tinted with the theme's colours.

use std::sync::LazyLock;

use iced::widget::svg;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Play,
    Pause,
    Stop,
    Prev,
    Next,
    PrevSurah,
    NextSurah,
    Repeat,
    RepeatOne,
    Moon,
    AutoNext,
    Gear,
    Close,
    Pin,
    Book,
    Mini,
    Expand,
    Minus,
    Plus,
    Check,
}

const OPEN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">"##;

fn body(icon: Icon) -> &'static str {
    match icon {
        Icon::Play => r##"<path d="M7 4.5v15l12-7.5z" fill="#000"/>"##,
        Icon::Pause => {
            r##"<rect x="6" y="4.5" width="4" height="15" rx="1" fill="#000"/><rect x="14" y="4.5" width="4" height="15" rx="1" fill="#000"/>"##
        }
        Icon::Stop => r##"<rect x="5.5" y="5.5" width="13" height="13" rx="1.5" fill="#000"/>"##,
        Icon::Prev => r##"<path d="M18 5v14L8 12z" fill="#000"/><path d="M6 5v14"/>"##,
        Icon::Next => r##"<path d="M6 5v14l10-7z" fill="#000"/><path d="M18 5v14"/>"##,
        Icon::PrevSurah => {
            r##"<path d="M12 6v12l-8-6z" fill="#000"/><path d="M20 6v12l-8-6z" fill="#000"/>"##
        }
        Icon::NextSurah => {
            r##"<path d="M4 6v12l8-6z" fill="#000"/><path d="M12 6v12l8-6z" fill="#000"/>"##
        }
        Icon::Repeat => {
            r##"<path d="M4 11V9a3 3 0 0 1 3-3h12"/><path d="M16 3l3 3-3 3"/><path d="M20 13v2a3 3 0 0 1-3 3H5"/><path d="M8 21l-3-3 3-3"/>"##
        }
        Icon::RepeatOne => {
            r##"<path d="M4 11V9a3 3 0 0 1 3-3h12"/><path d="M16 3l3 3-3 3"/><path d="M20 13v2a3 3 0 0 1-3 3H5"/><path d="M8 21l-3-3 3-3"/><path d="M11.5 10.5l1.5-1v5"/>"##
        }
        Icon::Moon => r##"<path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"/>"##,
        Icon::AutoNext => {
            r##"<path d="M4 7h10"/><path d="M4 12h10"/><path d="M4 17h6"/><path d="M15 14v6l5-3z" fill="#000"/>"##
        }
        Icon::Gear => {
            r##"<circle cx="12" cy="12" r="3"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>"##
        }
        Icon::Close => r##"<path d="M6 6l12 12M18 6L6 18"/>"##,
        Icon::Pin => r##"<path d="M9 3h6l-1 6 3 3v2H7v-2l3-3z"/><path d="M12 14v7"/>"##,
        Icon::Book => {
            r##"<path d="M3 5.5C5 4.5 8 4.5 12 6.5c4-2 7-2 9-1V19c-2-1-5-1-9 1-4-2-7-2-9-1z"/><path d="M12 6.5V20"/>"##
        }
        Icon::Mini => {
            r##"<rect x="3" y="5" width="18" height="14" rx="2"/><rect x="12" y="12" width="7" height="5" rx="1" fill="#000"/>"##
        }
        Icon::Expand => {
            r##"<path d="M14 4h6v6"/><path d="M10 20H4v-6"/><path d="M20 4l-7 7"/><path d="M4 20l7-7"/>"##
        }
        Icon::Minus => r##"<path d="M5 12h14"/>"##,
        Icon::Plus => r##"<path d="M5 12h14M12 5v14"/>"##,
        Icon::Check => r##"<path d="M5 12.5l4.5 4.5L19 7.5"/>"##,
    }
}

const ALL: [Icon; 20] = [
    Icon::Play,
    Icon::Pause,
    Icon::Stop,
    Icon::Prev,
    Icon::Next,
    Icon::PrevSurah,
    Icon::NextSurah,
    Icon::Repeat,
    Icon::RepeatOne,
    Icon::Moon,
    Icon::AutoNext,
    Icon::Gear,
    Icon::Close,
    Icon::Pin,
    Icon::Book,
    Icon::Mini,
    Icon::Expand,
    Icon::Minus,
    Icon::Plus,
    Icon::Check,
];

static HANDLES: LazyLock<Vec<(Icon, svg::Handle)>> = LazyLock::new(|| {
    ALL.iter()
        .map(|&i| {
            (
                i,
                svg::Handle::from_memory(format!("{OPEN}{}</svg>", body(i)).into_bytes()),
            )
        })
        .collect()
});

pub fn handle(icon: Icon) -> svg::Handle {
    HANDLES
        .iter()
        .find(|(i, _)| *i == icon)
        .map(|(_, h)| h.clone())
        .expect("every icon has a handle")
}

/// The window and tray icon: an open book on the accent colour, as RGBA.
pub fn app_icon_rgba(size: u32) -> Vec<u8> {
    let mut px = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
            // Rounded square.
            let r = 0.2;
            let dx = (fx - 0.5).abs() - (0.5 - r);
            let dy = (fy - 0.5).abs() - (0.5 - r);
            let outside = dx.max(0.0).hypot(dy.max(0.0)) > r;
            if outside {
                continue;
            }
            let mut c = [0x32u8, 0x99, 0x75, 0xff];
            // Two pages: light quads either side of a spine.
            let page_top = 0.30 + (fx - 0.5).abs() * -0.08;
            let in_page =
                fx > 0.2 && fx < 0.8 && fy > page_top && fy < 0.74 && (fx - 0.5).abs() > 0.025;
            if in_page {
                c = [0xf4, 0xef, 0xe4, 0xff];
                // Lines of text.
                let row = ((fy - 0.38) / 0.07).fract();
                if fy > 0.38
                    && fy < 0.68
                    && row < 0.28
                    && (fx - 0.5).abs() > 0.07
                    && (fx - 0.5).abs() < 0.24
                {
                    c = [0x8a, 0x9a, 0x8f, 0xff];
                }
            }
            let i = ((y * size + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    px
}
