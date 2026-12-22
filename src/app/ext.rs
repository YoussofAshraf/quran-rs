//! Requests from outside the window: the tray menu and notification actions.

use std::sync::{Mutex, OnceLock};

use futures::Stream;
use futures::channel::mpsc;

// Without the tray feature only notification actions send requests.
#[cfg_attr(not(feature = "tray"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ext {
    Show,
    Mini,
    PlayPause,
    Next,
    Prev,
    Stop,
    Quit,
}

static TX: OnceLock<mpsc::UnboundedSender<Ext>> = OnceLock::new();
static RX: Mutex<Option<mpsc::UnboundedReceiver<Ext>>> = Mutex::new(None);

pub fn init() {
    let (tx, rx) = mpsc::unbounded();
    if TX.set(tx).is_ok()
        && let Ok(mut r) = RX.lock()
    {
        *r = Some(rx);
    }
}

// Unused on macOS and Windows without the tray (no notification actions there).
#[cfg_attr(not(feature = "tray"), allow(dead_code))]
pub fn send(e: Ext) {
    if let Some(tx) = TX.get() {
        let _ = tx.unbounded_send(e);
    }
}

pub fn stream() -> impl Stream<Item = Ext> {
    use futures::StreamExt;
    let rx = RX.lock().ok().and_then(|mut r| r.take());
    futures::stream::iter(rx).flatten()
}
