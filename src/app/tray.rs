//! The tray icon and its menu. On Linux it lives on its own GTK thread (the
//! indicator needs a GTK main loop); on macOS and Windows on the main thread,
//! whose event loop iced already runs.

#[cfg(feature = "tray")]
use super::ext::Ext;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels {
    pub show: String,
    pub play: String,
    pub next: String,
    pub prev: String,
    pub stop: String,
    pub mini: String,
    pub quit: String,
}

#[cfg(feature = "tray")]
mod imp {
    use std::cell::RefCell;

    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    use super::{Ext, Labels};
    use crate::app::ext;

    struct Tray {
        icon: TrayIcon,
        items: Vec<(Ext, MenuItem)>,
    }

    thread_local! {
        static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
    }

    fn ext_of(id: &str) -> Option<Ext> {
        Some(match id {
            "show" => Ext::Show,
            "play" => Ext::PlayPause,
            "next" => Ext::Next,
            "prev" => Ext::Prev,
            "stop" => Ext::Stop,
            "mini" => Ext::Mini,
            "quit" => Ext::Quit,
            _ => return None,
        })
    }

    fn label(l: &Labels, e: Ext) -> &str {
        match e {
            Ext::Show => &l.show,
            Ext::PlayPause => &l.play,
            Ext::Next => &l.next,
            Ext::Prev => &l.prev,
            Ext::Stop => &l.stop,
            Ext::Mini => &l.mini,
            Ext::Quit => &l.quit,
        }
    }

    fn build(labels: &Labels, tooltip: &str) -> Result<Tray, String> {
        let menu = Menu::new();
        let order = [
            ("show", Ext::Show),
            ("mini", Ext::Mini),
            ("", Ext::Show),
            ("play", Ext::PlayPause),
            ("prev", Ext::Prev),
            ("next", Ext::Next),
            ("stop", Ext::Stop),
            ("", Ext::Show),
            ("quit", Ext::Quit),
        ];
        let mut items = Vec::new();
        for (id, e) in order {
            if id.is_empty() {
                menu.append(&PredefinedMenuItem::separator())
                    .map_err(|e| e.to_string())?;
                continue;
            }
            let item = MenuItem::with_id(id, label(labels, e), true, None);
            menu.append(&item).map_err(|e| e.to_string())?;
            items.push((e, item));
        }
        let size = 64;
        let icon = Icon::from_rgba(crate::app::icons::app_icon_rgba(size), size, size)
            .map_err(|e| e.to_string())?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(tooltip)
            .with_icon(icon)
            .with_title("")
            .build()
            .map_err(|e| e.to_string())?;
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(|e: MenuEvent| {
            if let Some(x) = ext_of(e.id.0.as_str()) {
                ext::send(x);
            }
        })));
        TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                ext::send(Ext::Show);
            }
        }));
        Ok(Tray { icon, items })
    }

    fn apply(tooltip: String, labels: Labels) {
        TRAY.with(|t| {
            if let Some(t) = t.borrow().as_ref() {
                let _ = t.icon.set_tooltip(Some(&tooltip));
                for (e, item) in &t.items {
                    item.set_text(label(&labels, *e));
                }
            }
        });
    }

    #[cfg(target_os = "linux")]
    pub fn start(labels: Labels, tooltip: String) -> bool {
        use std::sync::mpsc;
        use std::time::Duration;
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("tray".into())
            .spawn(move || {
                if let Err(e) = gtk::init() {
                    let _ = tx.send(Err(e.to_string()));
                    return;
                }
                // A missing indicator library makes the crate panic; that only
                // means no tray.
                let built = std::panic::catch_unwind(|| build(&labels, &tooltip))
                    .unwrap_or_else(|_| Err("no indicator library".into()));
                match built {
                    Ok(t) => {
                        TRAY.with(|slot| *slot.borrow_mut() = Some(t));
                        let _ = tx.send(Ok(()));
                        gtk::main();
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e));
                    }
                }
            });
        if spawned.is_err() {
            return false;
        }
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => true,
            Ok(Err(e)) => {
                log::warn!("tray: {e}");
                false
            }
            Err(_) => false,
        }
    }

    #[cfg(target_os = "linux")]
    pub fn update(tooltip: String, labels: Labels) {
        gtk::glib::MainContext::default().invoke(move || apply(tooltip, labels));
    }

    #[cfg(not(target_os = "linux"))]
    pub fn start(labels: Labels, tooltip: String) -> bool {
        match build(&labels, &tooltip) {
            Ok(t) => {
                TRAY.with(|slot| *slot.borrow_mut() = Some(t));
                true
            }
            Err(e) => {
                log::warn!("tray: {e}");
                false
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn update(tooltip: String, labels: Labels) {
        apply(tooltip, labels);
    }
}

#[cfg(not(feature = "tray"))]
mod imp {
    use super::Labels;

    pub fn start(_labels: Labels, _tooltip: String) -> bool {
        false
    }

    pub fn update(_tooltip: String, _labels: Labels) {}
}

pub use imp::{start, update};
