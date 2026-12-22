//! Playback on a dedicated thread (the output stream isn't `Send` on every
//! platform). One rodio player whose queue holds the ayah being recited and,
//! appended behind it, the next one, so ayat follow each other without a gap.
//! Each queued ayah is wrapped in two silent markers that report when it
//! starts and ends.

use std::io::Cursor;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use futures::channel::mpsc as fmpsc;
use rodio::source::EmptyCallback;
use rodio::{Decoder, Player, Source};

/// A queued recitation: an ayah's audio and the id it reports back with.
pub type Id = u64;

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The ayah `id` began. Its length, if known.
    Started(Id, Duration),
    /// The ayah `id` played to the end.
    Ended(Id),
    /// The audio for `id` couldn't be decoded.
    Error(Id),
    /// No output device.
    NoDevice,
}

enum Cmd {
    /// Drop whatever is queued and recite this now.
    Play(Id, Vec<u8>),
    /// Recite this after what is queued.
    Queue(Id, Vec<u8>),
    Pause,
    Resume,
    Stop,
    Volume(f32),
}

/// Talks to the audio thread. Cheap to clone.
#[derive(Clone)]
pub struct Audio {
    tx: mpsc::Sender<Cmd>,
    player: Arc<Mutex<Option<Arc<Player>>>>,
}

impl std::fmt::Debug for Audio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Audio")
    }
}

static EVENTS: Mutex<Option<fmpsc::UnboundedReceiver<Event>>> = Mutex::new(None);

/// The stream of playback events. Can be taken once.
pub fn take_events() -> Option<fmpsc::UnboundedReceiver<Event>> {
    EVENTS.lock().ok()?.take()
}

impl Audio {
    /// Starts the audio thread.
    pub fn start() -> Audio {
        let (tx, rx) = mpsc::channel::<Cmd>();
        let (etx, erx) = fmpsc::unbounded::<Event>();
        if let Ok(mut e) = EVENTS.lock() {
            *e = Some(erx);
        }
        let shared: Arc<Mutex<Option<Arc<Player>>>> = Arc::new(Mutex::new(None));
        let player_slot = shared.clone();
        thread::Builder::new()
            .name("audio".into())
            .spawn(move || run(rx, etx, player_slot))
            .expect("spawn audio thread");
        Audio { tx, player: shared }
    }

    pub fn play(&self, id: Id, bytes: Vec<u8>) {
        let _ = self.tx.send(Cmd::Play(id, bytes));
    }

    pub fn queue(&self, id: Id, bytes: Vec<u8>) {
        let _ = self.tx.send(Cmd::Queue(id, bytes));
    }

    pub fn pause(&self) {
        let _ = self.tx.send(Cmd::Pause);
    }

    pub fn resume(&self) {
        let _ = self.tx.send(Cmd::Resume);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(Cmd::Stop);
    }

    pub fn set_volume(&self, v: f32) {
        let _ = self.tx.send(Cmd::Volume(v.clamp(0.0, 1.0)));
    }

    /// How far into the current ayah playback is.
    pub fn position(&self) -> Duration {
        self.player
            .lock()
            .ok()
            .and_then(|p| p.as_ref().map(|p| p.get_pos()))
            .unwrap_or_default()
    }
}

fn run(
    rx: mpsc::Receiver<Cmd>,
    events: fmpsc::UnboundedSender<Event>,
    slot: Arc<Mutex<Option<Arc<Player>>>>,
) {
    // Opened lazily, on the first command that needs it, so a machine with
    // no sound device can still read.
    let mut sink: Option<rodio::MixerDeviceSink> = None;
    let mut player: Option<Arc<Player>> = None;
    let mut volume = 1.0f32;

    while let Ok(cmd) = rx.recv() {
        if player.is_none() && matches!(cmd, Cmd::Play(..) | Cmd::Queue(..)) {
            match rodio::DeviceSinkBuilder::open_default_sink() {
                Ok(mut s) => {
                    s.log_on_drop(false);
                    let p = Arc::new(Player::connect_new(s.mixer()));
                    p.set_volume(volume);
                    if let Ok(mut sl) = slot.lock() {
                        *sl = Some(p.clone());
                    }
                    player = Some(p);
                    sink = Some(s);
                }
                Err(e) => {
                    log::warn!("audio: no output device: {e}");
                    let _ = events.unbounded_send(Event::NoDevice);
                    continue;
                }
            }
        }
        let Some(p) = player.as_ref() else { continue };
        match cmd {
            Cmd::Play(id, bytes) => {
                p.clear();
                enqueue(p, id, bytes, &events);
                p.play();
            }
            Cmd::Queue(id, bytes) => enqueue(p, id, bytes, &events),
            Cmd::Pause => p.pause(),
            Cmd::Resume => p.play(),
            Cmd::Stop => p.clear(),
            Cmd::Volume(v) => {
                volume = v;
                p.set_volume(v);
            }
        }
    }
    drop(player);
    drop(sink);
}

fn enqueue(p: &Player, id: Id, bytes: Vec<u8>, events: &fmpsc::UnboundedSender<Event>) {
    let len = bytes.len() as u64;
    let decoder = Decoder::builder()
        .with_data(Cursor::new(bytes))
        .with_byte_len(len)
        .with_gapless(true)
        .with_hint("mp3")
        .with_mime_type("audio/mpeg")
        .build();
    let decoder = match decoder {
        Ok(d) => d,
        Err(e) => {
            log::warn!("audio: can't decode ayah {id}: {e}");
            let _ = events.unbounded_send(Event::Error(id));
            return;
        }
    };
    // MP3 at the CDN's 128 kbit/s when the stream doesn't say.
    let duration = decoder
        .total_duration()
        .unwrap_or(Duration::from_millis(len * 8 / 128));
    let (e1, e2) = (events.clone(), events.clone());
    p.append(EmptyCallback::new(Box::new(move || {
        let _ = e1.unbounded_send(Event::Started(id, duration));
    })));
    p.append(decoder);
    p.append(EmptyCallback::new(Box::new(move || {
        let _ = e2.unbounded_send(Event::Ended(id));
    })));
}
