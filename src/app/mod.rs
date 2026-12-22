//! The application: state, messages and the update logic. The behaviour
//! follows the plugin's `BarWidget.qml` and `Reader.qml`; the views are in
//! `view.rs`, `card.rs` and `settings.rs`.

mod card;
pub mod ext;
pub mod icons;
mod settings;
pub mod theme;
pub mod tray;
mod view;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, NaiveDateTime};
use iced::keyboard::{self, key};
use iced::widget::{combo_box, operation, scrollable};
use iced::{Size, Subscription, Task, window};

use quran::audio::{self, Audio, Id};
use quran::data;
use quran::i18n::{Lang, num, t, ta, tn};
use quran::model::{self, Pos, Repeat, Sleep, State, SurahText};
use quran::net::{self, FetchError, LoadError};
use quran::storage::{self, Config, LangChoice, Paths, QuranFont, ThemeChoice};
use quran::tafsir::{Tafsir, TafsirError};

use ext::Ext;
use theme::Palette;

pub const AYAT_ID: &str = "ayat";
pub const SETTINGS_ID: &str = "settings";
const SURAH_CACHE: usize = 12;
const TAFSIR_CACHE: usize = 40;
const AUDIO_CACHE: usize = 8;
const SAVE_DELAY: Duration = Duration::from_millis(1500);
/// Wide enough for the sidebar.
pub const WIDE: f32 = 860.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Play {
    Stopped,
    Buffering,
    Playing,
    Paused,
}

/// The tafseer card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    pub surah: u16,
    pub ayah: u16,
    /// Stays open when the pointer leaves.
    pub pinned: bool,
    /// Opened with T: stays open and follows the current ayah.
    pub by_key: bool,
    pub more_en: bool,
    pub more_ar: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurahOption {
    pub n: u16,
    pub label: String,
}

impl std::fmt::Display for SurahOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice<T> {
    pub value: T,
    pub label: String,
}

impl<T> std::fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    MainOpened(window::Id),
    MiniOpened(window::Id),
    CloseRequested(window::Id),
    Resized(window::Id, Size),
    SystemTheme(iced::theme::Mode),

    SurahLoaded(u16, String, Result<Arc<SurahText>, LoadError>),
    Retry,
    AudioLoaded {
        id: Id,
        url: String,
        now: bool,
        result: Result<Arc<Vec<u8>>, FetchError>,
    },
    Audio(audio::Event),
    TafsirLoaded(u16, u16, Result<Arc<Tafsir>, TafsirError>),

    PlayPause,
    Stop,
    Step(i32),
    SurahStep(i32),
    OpenSurah(u16),
    PickSurah(SurahOption),
    SurahFilter(String),
    ClickAyah(u16),
    PickReciter(Choice<&'static str>),
    CycleRepeat,
    CycleSleep,
    SetAutoNext(bool),
    Font(i32),
    MarkPage,
    ContinueTarget,

    HoverEnter(u16),
    HoverExit(u16),
    HoverFire(u64, u16),
    HoverClose(u64),
    CardEnter,
    CardExit,
    ToggleTafsir,
    CloseCard,
    PinCard,
    MoreEn,
    MoreAr,

    ToggleSettings,
    SetLang(Choice<LangChoice>),
    SetTheme(Choice<ThemeChoice>),
    SetQuranFont(Choice<QuranFont>),
    SetVolume(f32),
    SetTarget(u16),
    ResetToday,
    SetTafsirHover(bool),
    SetCloseToTray(bool),
    SetReminders(bool),
    NewTime(String),
    AddTime,
    RemoveTime(usize),
    ToggleDay(usize),
    SetReminderText(String),
    SetSkipWhenDone(bool),
    SetKahf(bool),
    TestReminder,

    Key(keyboard::Event),
    Tick,
    SlowTick,
    External(Ext),
    ToggleMini,
    ShowMain,
    RowSize(u16, Size),
    HeaderSize(Size),
    Scrolled(scrollable::Viewport),
    Refollow(u16),
}

pub struct App {
    paths: Option<Paths>,
    pub config: Config,
    pub state: State,
    pub lang: Lang,
    pub palette: Palette,
    system_dark: Option<bool>,
    pub main: Option<window::Id>,
    pub mini: Option<window::Id>,
    audio: Audio,

    surahs: Vec<Arc<SurahText>>,
    loading: Option<(u16, String)>,
    pub load_error: Option<LoadError>,

    pub play: Play,
    next_id: Id,
    current: Option<(Id, Pos)>,
    want_play: bool,
    pub duration: Duration,
    pub audio_error: bool,
    audio_cache: Vec<(String, Arc<Vec<u8>>)>,
    fetching_audio: Vec<String>,
    pub sleep: Sleep,
    sleep_ends: Option<Instant>,
    fade: f32,

    tafsirs: Vec<((u16, u16), Arc<Tafsir>)>,
    tafsir_loading: Option<(u16, u16)>,
    tafsir_wanted: Option<(u16, u16)>,
    pub tafsir_error: Option<((u16, u16), TafsirError)>,
    pub card: Option<Card>,
    card_hovered: bool,
    hover_gen: u64,
    pub hovered: Option<u16>,

    pub settings_open: bool,
    pub width: f32,
    row_heights: HashMap<u16, f32>,
    header_h: f32,
    viewport: Option<scrollable::Viewport>,
    follow: Option<(u16, u8)>,
    pub surah_box: combo_box::State<SurahOption>,
    pub surah_filter: String,
    pub new_time: String,
    pub today: String,
    pub next_reminder: Option<NaiveDateTime>,
    save_at: Option<Instant>,
    config_dirty: bool,
    tray: bool,
    tray_sent: Option<(String, tray::Labels)>,
}

fn main_settings() -> window::Settings {
    window::Settings {
        size: Size::new(1080.0, 760.0),
        min_size: Some(Size::new(420.0, 420.0)),
        exit_on_close_request: false,
        icon: window_icon(),
        platform_specific: platform(),
        ..window::Settings::default()
    }
}

const MINI_SIZE: Size = Size::new(400.0, 132.0);

fn mini_settings() -> window::Settings {
    window::Settings {
        // A fixed size makes tiling compositors (sway, Hyprland) float it.
        size: MINI_SIZE,
        min_size: Some(MINI_SIZE),
        max_size: Some(MINI_SIZE),
        resizable: false,
        level: window::Level::AlwaysOnTop,
        exit_on_close_request: false,
        icon: window_icon(),
        platform_specific: platform(),
        ..window::Settings::default()
    }
}

fn window_icon() -> Option<window::Icon> {
    window::icon::from_rgba(icons::app_icon_rgba(64), 64, 64).ok()
}

impl App {
    pub fn boot() -> (App, Task<Message>) {
        ext::init();
        let paths = Paths::system();
        let config = paths.as_ref().map(storage::load_config).unwrap_or_default();
        let (state, imported) = paths.as_ref().map(storage::load_state).unwrap_or_default();
        let lang = config.language.resolve();
        let audio = Audio::start();
        audio.set_volume(config.volume);
        let today = model::day_key(Local::now().date_naive());
        let mut app = App {
            palette: theme::palette(config.theme, None),
            paths,
            config,
            state,
            lang,
            system_dark: None,
            main: None,
            mini: None,
            audio,
            surahs: Vec::new(),
            loading: None,
            load_error: None,
            play: Play::Stopped,
            next_id: 1,
            current: None,
            want_play: false,
            duration: Duration::ZERO,
            audio_error: false,
            audio_cache: Vec::new(),
            fetching_audio: Vec::new(),
            sleep: Sleep::Off,
            sleep_ends: None,
            fade: 1.0,
            tafsirs: Vec::new(),
            tafsir_loading: None,
            tafsir_wanted: None,
            tafsir_error: None,
            card: None,
            card_hovered: false,
            hover_gen: 0,
            hovered: None,
            settings_open: false,
            width: 1080.0,
            row_heights: HashMap::new(),
            header_h: 0.0,
            viewport: None,
            follow: None,
            surah_box: combo_box::State::new(Vec::new()),
            surah_filter: String::new(),
            new_time: String::new(),
            today,
            next_reminder: None,
            save_at: None,
            config_dirty: false,
            tray: false,
            tray_sent: None,
        };
        app.rebuild_options();
        app.schedule_reminder();
        if imported {
            app.save_at = Some(Instant::now());
        }
        let (_, open) = window::open(main_settings());
        app.follow = Some((app.state.ayah, 0));
        let load = app.ensure_loaded();
        let theme = iced::system::theme().map(Message::SystemTheme);
        // macOS and Windows want the tray made on the main thread once the
        // event loop runs; Linux has its own thread for it.
        app.start_tray();
        (
            app,
            Task::batch([open.map(Message::MainOpened), load, theme]),
        )
    }

    pub fn t(&self, key: &str) -> String {
        t(self.lang, key)
    }

    pub fn ta(&self, key: &str, args: &[&str]) -> String {
        ta(self.lang, key, args)
    }

    pub fn tn(&self, key: &str, n: u64, args: &[&str]) -> String {
        tn(self.lang, key, n, args)
    }

    pub fn num(&self, n: impl ToString) -> String {
        num(self.lang, n)
    }

    pub fn arabic(&self) -> bool {
        self.lang == Lang::Ar
    }

    pub fn surah_name(&self, n: u16) -> String {
        if self.arabic() {
            model::plain_arabic_name(n)
        } else {
            data::surah(n).name.to_string()
        }
    }

    fn rebuild_options(&mut self) {
        let opts = (1..=model::SURAH_COUNT)
            .map(|n| self.surah_option(n))
            .collect();
        self.surah_box = combo_box::State::new(opts);
    }

    pub fn surah_option(&self, n: u16) -> SurahOption {
        let plain = model::plain_arabic_name(n);
        let name = data::surah(n).name;
        let label = if self.arabic() {
            format!("{}. {plain} — {name}", self.num(n))
        } else {
            format!("{n}. {name} — {plain}")
        };
        SurahOption { n, label }
    }

    pub fn reciter_options(&self) -> Vec<Choice<&'static str>> {
        model::RECITERS
            .iter()
            .map(|r| Choice {
                value: r.id,
                label: if self.arabic() {
                    r.ar.into()
                } else {
                    r.en.into()
                },
            })
            .collect()
    }

    pub fn text(&self) -> Option<&Arc<SurahText>> {
        self.surahs
            .iter()
            .find(|s| s.surah == self.state.surah && s.reciter == self.state.reciter)
    }

    pub fn count(&self) -> u16 {
        data::surah(self.state.surah).ayat
    }

    pub fn started(&self) -> bool {
        self.play != Play::Stopped
    }

    pub fn playing(&self) -> bool {
        matches!(self.play, Play::Playing | Play::Buffering)
    }

    pub fn current_page(&self) -> u16 {
        model::page_of(self.state.surah, self.state.ayah)
    }

    pub fn pages_today(&self) -> usize {
        model::pages_today(&self.state.reading, &self.today).len()
    }

    pub fn streak(&self) -> u32 {
        model::streak(&self.state.history, &self.today, self.state.target)
    }

    /// How far into the ayah the reciter is, 0–1.
    pub fn progress(&self) -> f32 {
        if self.play == Play::Stopped || self.play == Play::Buffering || self.duration.is_zero() {
            return 0.0;
        }
        (self.audio.position().as_secs_f32() / self.duration.as_secs_f32()).clamp(0.0, 1.0)
    }

    pub fn sleep_remaining_ms(&self) -> Option<i64> {
        self.sleep_ends
            .map(|e| e.saturating_duration_since(Instant::now()).as_millis() as i64)
    }

    pub fn storage_dir(&self) -> String {
        self.paths
            .as_ref()
            .map(|p| p.data.display().to_string())
            .unwrap_or_default()
    }

    pub fn tafsir(&self, surah: u16, ayah: u16) -> Option<&Arc<Tafsir>> {
        self.tafsirs
            .iter()
            .find(|(k, _)| *k == (surah, ayah))
            .map(|(_, t)| t)
    }

    pub fn tooltip(&self) -> String {
        let mut s = if self.started() {
            self.ta(
                "tooltip.playing",
                &[
                    &self.surah_name(self.state.surah),
                    &self.num(self.state.ayah),
                    model::reciter_name(&self.state.reciter, self.arabic()),
                ],
            )
        } else {
            self.t("tooltip.idle")
        };
        s.push('\n');
        s.push_str(&self.ta(
            "target.short",
            &[&self.num(self.pages_today()), &self.num(self.state.target)],
        ));
        s
    }

    fn tray_labels(&self) -> tray::Labels {
        tray::Labels {
            show: self.t("tray.show"),
            play: format!(
                "{} / {}",
                strip_key(&self.t("play")),
                strip_key(&self.t("pause"))
            ),
            next: strip_key(&self.t("next")),
            prev: strip_key(&self.t("prev")),
            stop: self.t("stop"),
            mini: self.t("tray.mini"),
            quit: self.t("tray.quit"),
        }
    }

    fn start_tray(&mut self) {
        let labels = self.tray_labels();
        let tooltip = self.tooltip();
        self.tray = tray::start(labels.clone(), tooltip.clone());
        if self.tray {
            self.tray_sent = Some((tooltip, labels));
        }
    }

    fn sync_tray(&mut self) {
        if !self.tray {
            return;
        }
        let now = (self.tooltip(), self.tray_labels());
        if self.tray_sent.as_ref() != Some(&now) {
            tray::update(now.0.clone(), now.1.clone());
            self.tray_sent = Some(now);
        }
    }

    fn dirty(&mut self) {
        self.save_at = Some(Instant::now() + SAVE_DELAY);
    }

    fn config_changed(&mut self) {
        self.config_dirty = true;
        self.dirty();
    }

    fn save_now(&mut self) {
        self.save_at = None;
        let Some(p) = &self.paths else { return };
        if let Err(e) = storage::save_state(p, &self.state) {
            log::warn!("can't save progress: {e}");
        }
        if self.config_dirty {
            self.config_dirty = false;
            if let Err(e) = storage::save_config(p, &self.config) {
                log::warn!("can't save settings: {e}");
            }
        }
    }

    fn apply_volume(&self) {
        self.audio.set_volume(self.config.volume * self.fade);
    }

    // ---------- Loading ----------

    fn ensure_loaded(&mut self) -> Task<Message> {
        let key = (self.state.surah, self.state.reciter.clone());
        if let Some(i) = self
            .surahs
            .iter()
            .position(|s| s.surah == key.0 && s.reciter == key.1)
        {
            let s = self.surahs.remove(i);
            self.surahs.push(s);
            self.load_error = None;
            if self.want_play {
                self.want_play = false;
                return self.play_ayah(self.state.ayah);
            }
            return self.scroll_task();
        }
        if self.loading.is_some() {
            return Task::none();
        }
        self.load_error = None;
        self.loading = Some(key.clone());
        let (s, r) = key;
        Task::perform(net::fetch_surah(s, r.clone()), move |res| {
            Message::SurahLoaded(s, r.clone(), res.map(Arc::new))
        })
    }

    fn open_surah(&mut self, n: u16, ayah: u16, play: bool) -> Task<Message> {
        self.stop_playback();
        let n = model::clamp_surah(i64::from(n));
        if n != self.state.surah {
            self.row_heights.clear();
            self.header_h = 0.0;
        }
        self.state.surah = n;
        self.state.ayah = ayah.clamp(1, data::surah(n).ayat);
        self.want_play = play;
        if self.card.is_some_and(|c| !c.pinned || c.surah != n) {
            self.card = None;
        }
        self.follow = Some((self.state.ayah, 0));
        self.dirty();
        let scroll = operation::snap_to(AYAT_ID, scrollable::RelativeOffset::START);
        Task::batch([scroll, self.ensure_loaded()])
    }

    // ---------- Playback ----------

    fn stop_playback(&mut self) {
        self.audio.stop();
        self.current = None;
        self.play = Play::Stopped;
        self.want_play = false;
        self.duration = Duration::ZERO;
    }

    fn cached_audio(&mut self, url: &str) -> Option<Arc<Vec<u8>>> {
        let i = self.audio_cache.iter().position(|(u, _)| u == url)?;
        let e = self.audio_cache.remove(i);
        let bytes = e.1.clone();
        self.audio_cache.push(e);
        Some(bytes)
    }

    fn fetch_audio(&mut self, id: Id, url: String, now: bool) -> Task<Message> {
        if !now && self.fetching_audio.contains(&url) {
            return Task::none();
        }
        self.fetching_audio.push(url.clone());
        Task::perform(net::fetch_audio(url.clone()), move |r| {
            Message::AudioLoaded {
                id,
                url: url.clone(),
                now,
                result: r.map(Arc::new),
            }
        })
    }

    fn play_ayah(&mut self, n: u16) -> Task<Message> {
        let Some(text) = self.text().cloned() else {
            self.want_play = true;
            return self.ensure_loaded();
        };
        let n = n.clamp(1, text.ayat.len() as u16);
        let Some(ayah) = text.ayat.get(usize::from(n) - 1) else {
            return Task::none();
        };
        self.state.ayah = n;
        self.follow = Some((n, 0));
        self.follow_card();
        self.dirty();
        let id = self.next_id;
        self.next_id += 1;
        self.current = Some((
            id,
            Pos {
                surah: text.surah,
                ayah: n,
            },
        ));
        self.play = Play::Buffering;
        self.audio_error = false;
        self.duration = Duration::ZERO;
        let url = ayah.audio.clone();
        let task = match self.cached_audio(&url) {
            Some(bytes) => {
                self.audio.play(id, bytes.to_vec());
                self.preload()
            }
            None => {
                self.audio.stop();
                self.fetch_audio(id, url, true)
            }
        };
        Task::batch([task, self.scroll_task()])
    }

    /// Fetches the next ayah's audio ahead of time, within the same surah.
    fn preload(&mut self) -> Task<Message> {
        let Some((_, pos)) = self.current else {
            return Task::none();
        };
        let Some(text) = self.text().cloned() else {
            return Task::none();
        };
        let count = text.ayat.len() as u16;
        let Some(next) = model::after(
            pos.surah,
            pos.ayah,
            count,
            self.state.repeat,
            self.state.auto_next,
        ) else {
            return Task::none();
        };
        if next.surah != pos.surah || next.ayah == pos.ayah {
            return Task::none();
        }
        let Some(a) = text.ayat.get(usize::from(next.ayah) - 1) else {
            return Task::none();
        };
        if self.audio_cache.iter().any(|(u, _)| *u == a.audio) {
            return Task::none();
        }
        let url = a.audio.clone();
        self.fetch_audio(0, url, false)
    }

    fn mark_read(&mut self, surah: u16, ayah: u16, count: u16) {
        if model::ends_page(surah, ayah, count) {
            self.record_page(model::page_of(surah, ayah));
        }
    }

    fn record_page(&mut self, page: u16) {
        self.today = model::day_key(Local::now().date_naive());
        let r = model::record_page(
            &self.state.reading,
            &self.state.history,
            &self.today,
            page,
            self.state.target,
        );
        self.state.reading = r.reading;
        self.state.history = r.history;
        self.dirty();
        if r.reached_target {
            let st = self.streak();
            let target = self.state.target;
            let body = self.ta(
                "target.doneBody",
                &[
                    &self.tn("pages", u64::from(target), &[]),
                    &self.tn("streak.days", u64::from(st), &[]),
                ],
            );
            notify(&self.t("target.doneTitle"), &body, None);
        }
    }

    fn advance(&mut self) -> Task<Message> {
        let Some((_, pos)) = self.current else {
            return Task::none();
        };
        let count = data::surah(pos.surah).ayat;
        self.mark_read(pos.surah, pos.ayah, count);
        if self.sleep == Sleep::SurahEnd && pos.ayah == count && self.state.repeat != Repeat::Ayah {
            self.stop_playback();
            self.sleep = Sleep::Off;
            return Task::none();
        }
        match model::after(
            pos.surah,
            pos.ayah,
            count,
            self.state.repeat,
            self.state.auto_next,
        ) {
            None => {
                self.stop_playback();
                self.state.ayah = 1;
                self.follow = Some((1, 0));
                self.dirty();
                self.scroll_task()
            }
            Some(next) if next.surah == pos.surah => self.play_ayah(next.ayah),
            Some(next) => self.open_surah(next.surah, 1, true),
        }
    }

    fn step(&mut self, delta: i32) -> Task<Message> {
        let count = self.count();
        if !self.started() && delta > 0 {
            self.mark_read(self.state.surah, self.state.ayah, count);
        }
        let n = (i32::from(self.state.ayah) + delta).clamp(1, i32::from(count)) as u16;
        if self.started() {
            self.play_ayah(n)
        } else {
            self.state.ayah = n;
            self.follow = Some((n, 0));
            self.follow_card();
            self.dirty();
            self.scroll_task()
        }
    }

    fn toggle_play(&mut self) -> Task<Message> {
        match self.play {
            Play::Stopped => self.play_ayah(self.state.ayah),
            Play::Playing | Play::Buffering => {
                self.audio.pause();
                self.play = Play::Paused;
                Task::none()
            }
            Play::Paused => {
                self.audio.resume();
                self.play = if self.duration.is_zero() {
                    Play::Buffering
                } else {
                    Play::Playing
                };
                Task::none()
            }
        }
    }

    fn go_to_page(&mut self, p: u16) -> Task<Message> {
        let start = model::page_start(p.clamp(1, data::PAGES));
        if start.surah == self.state.surah {
            if self.started() {
                self.play_ayah(start.ayah)
            } else {
                self.state.ayah = start.ayah;
                self.follow = Some((start.ayah, 0));
                self.dirty();
                self.scroll_task()
            }
        } else {
            let play = self.playing();
            self.open_surah(start.surah, start.ayah, play)
        }
    }

    // ---------- Follow-scroll ----------

    /// Keeps the current ayah in view: leaves the list alone while the ayah
    /// sits in the upper part, otherwise brings it to just above the middle.
    /// Row heights are known only for rows that have been on screen, so the
    /// rest are estimated and the scroll is corrected as they appear.
    fn scroll_task(&mut self) -> Task<Message> {
        let Some((ayah, tries)) = self.follow else {
            return Task::none();
        };
        let Some(vp) = self.viewport else {
            return Task::none();
        };
        if self.text().is_none() {
            return Task::none();
        }
        let spacing = view::ROW_SPACING;
        let known: Vec<f32> = self.row_heights.values().copied().collect();
        let avg = if known.is_empty() {
            90.0 * self.state.font_scale
        } else {
            known.iter().sum::<f32>() / known.len() as f32
        };
        let mut top = self.header_h + view::LIST_PADDING;
        for n in 1..ayah {
            top += self.row_heights.get(&n).copied().unwrap_or(avg) + spacing;
        }
        let h = self.row_heights.get(&ayah).copied().unwrap_or(avg);
        let view_h = vp.bounds().height;
        let y = vp.absolute_offset().y;
        let rel = top - y;
        let exact = (1..=ayah).all(|n| self.row_heights.contains_key(&n));
        if rel >= view_h * 0.05 && rel + h.min(view_h * 0.5) <= view_h * 0.7 {
            if exact || tries >= 3 {
                self.follow = None;
            }
            return Task::none();
        }
        let target = if ayah == 1 {
            0.0
        } else if h > view_h * 0.6 {
            top - 12.0
        } else {
            top - (view_h - h) / 2.0
        };
        let max = (vp.content_bounds().height - view_h).max(0.0);
        let target = target.clamp(0.0, max);
        self.follow = if exact || tries >= 3 {
            None
        } else {
            Some((ayah, tries + 1))
        };
        operation::scroll_to(
            AYAT_ID,
            scrollable::AbsoluteOffset {
                x: None,
                y: Some(target),
            },
        )
    }

    // ---------- Tafseer ----------

    fn open_card(&mut self, ayah: u16, by_key: bool) -> Task<Message> {
        let surah = self.state.surah;
        let keep = self.card.filter(|c| c.surah == surah && c.ayah == ayah);
        self.card = Some(Card {
            surah,
            ayah,
            pinned: keep.is_some_and(|c| c.pinned),
            by_key: by_key || keep.is_some_and(|c| c.by_key),
            more_en: false,
            more_ar: false,
        });
        self.request_tafsir(surah, ayah)
    }

    /// A card opened with T moves along with the recitation.
    fn follow_card(&mut self) {
        if let Some(c) = self.card.as_mut()
            && c.by_key
            && c.surah == self.state.surah
            && c.ayah != self.state.ayah
        {
            c.ayah = self.state.ayah;
            c.more_en = false;
            c.more_ar = false;
        }
    }

    fn card_task(&mut self) -> Task<Message> {
        match self.card {
            Some(c) => self.request_tafsir(c.surah, c.ayah),
            None => Task::none(),
        }
    }

    fn request_tafsir(&mut self, surah: u16, ayah: u16) -> Task<Message> {
        if let Some(i) = self.tafsirs.iter().position(|(k, _)| *k == (surah, ayah)) {
            let e = self.tafsirs.remove(i);
            self.tafsirs.push(e);
            return Task::none();
        }
        if self.tafsir_loading == Some((surah, ayah)) {
            return Task::none();
        }
        if self.tafsir_loading.is_some() {
            self.tafsir_wanted = Some((surah, ayah));
            return Task::none();
        }
        if self.tafsir_error.is_some_and(|(k, _)| k == (surah, ayah)) {
            self.tafsir_error = None;
        }
        self.tafsir_loading = Some((surah, ayah));
        Task::perform(net::fetch_tafsir(surah, ayah), move |r| {
            Message::TafsirLoaded(surah, ayah, r.map(Arc::new))
        })
    }

    fn hover_card(&self) -> bool {
        self.card.is_some_and(|c| !c.pinned && !c.by_key)
    }

    fn later(ms: u64, m: Message) -> Task<Message> {
        Task::perform(tokio::time::sleep(Duration::from_millis(ms)), move |_| {
            m.clone()
        })
    }

    // ---------- Reminders ----------

    fn schedule_reminder(&mut self) {
        let r = &self.state.reminders;
        self.next_reminder = if r.enabled {
            model::next_reminder(Local::now().naive_local(), &r.times, &r.days)
        } else {
            None
        };
    }

    fn remind(&mut self, test: bool) {
        let done = self.pages_today();
        let target = self.state.target;
        let r = &self.state.reminders;
        if !test && r.skip_when_done && done >= usize::from(target) {
            return;
        }
        let mut body = if r.message.trim().is_empty() {
            self.ta(
                "reminder.body",
                &[&self.num(done), &self.tn("pages", u64::from(target), &[])],
            )
        } else {
            r.message.clone()
        };
        if r.kahf && Local::now().weekday() == chrono::Weekday::Fri {
            body.push('\n');
            body.push_str(&self.t("reminder.kahf"));
        }
        notify(
            &self.t("reminder.title"),
            &body,
            Some(self.t("reminder.open")),
        );
    }

    // ---------- Windows ----------

    fn show_main(&mut self) -> Task<Message> {
        match self.main {
            Some(id) => window::gain_focus(id),
            None => {
                let (_, open) = window::open(main_settings());
                open.map(Message::MainOpened)
            }
        }
    }

    fn toggle_mini(&mut self) -> Task<Message> {
        match self.mini {
            Some(id) => {
                self.mini = None;
                window::close(id)
            }
            None => {
                let (_, open) = window::open(mini_settings());
                open.map(Message::MiniOpened)
            }
        }
    }

    fn quit(&mut self) -> Task<Message> {
        self.audio.stop();
        self.save_now();
        iced::exit()
    }

    fn on_key(&mut self, ev: keyboard::Event) -> Task<Message> {
        let keyboard::Event::KeyPressed { key, modifiers, .. } = ev else {
            return Task::none();
        };
        if modifiers.control() || modifiers.alt() || modifiers.logo() {
            return Task::none();
        }
        let m = match key.as_ref() {
            keyboard::Key::Named(key::Named::Space) => Message::PlayPause,
            keyboard::Key::Named(key::Named::ArrowDown) => Message::Step(1),
            keyboard::Key::Named(key::Named::ArrowUp) => Message::Step(-1),
            keyboard::Key::Named(key::Named::Escape) => {
                if self.card.is_some() {
                    Message::CloseCard
                } else if self.settings_open {
                    Message::ToggleSettings
                } else {
                    return Task::none();
                }
            }
            keyboard::Key::Character(c) => match c.to_lowercase().as_str() {
                "j" => Message::Step(1),
                "k" => Message::Step(-1),
                "n" => Message::SurahStep(1),
                "p" => Message::SurahStep(-1),
                "s" => Message::CycleSleep,
                "r" => Message::CycleRepeat,
                "a" => Message::SetAutoNext(!self.state.auto_next),
                "t" => Message::ToggleTafsir,
                "m" => Message::MarkPage,
                "w" => Message::ToggleMini,
                "+" | "=" => Message::Font(1),
                "-" | "_" => Message::Font(-1),
                "," => Message::ToggleSettings,
                _ => return Task::none(),
            },
            _ => return Task::none(),
        };
        self.update(m)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let before = self.layout_key();
        let task = self.handle(message);
        let task = Task::batch([task, self.card_tafsir_task()]);
        if self.layout_key() != before && self.text().is_some() {
            // The ayat reflowed (the card docked, the window or the text size
            // changed): keep the ayah that matters in view, not the old offset.
            let anchor = self
                .card
                .filter(|c| c.surah == self.state.surah)
                .map_or(self.state.ayah, |c| c.ayah);
            // Rows report their new heights over the next frames; follow
            // once they have, or the old heights would say it is in view.
            self.sync_tray();
            return Task::batch([task, Self::later(160, Message::Refollow(anchor))]);
        }
        self.sync_tray();
        task
    }

    /// The open card's ayah always gets its tafseer: the card follows the
    /// recitation, and a request queued behind one in flight can be dropped
    /// when the card has moved on by the time that one lands. Not retried
    /// after an error (the card offers a retry button).
    fn card_tafsir_task(&mut self) -> Task<Message> {
        let Some(c) = self.card else {
            return Task::none();
        };
        let key = (c.surah, c.ayah);
        let cached = self.tafsirs.iter().any(|(k, _)| *k == key);
        let failed = self.tafsir_error.as_ref().is_some_and(|(k, _)| *k == key);
        if cached || failed || self.tafsir_loading.is_some() {
            return Task::none();
        }
        self.request_tafsir(c.surah, c.ayah)
    }

    /// Everything that changes how wide the ayat are, so how they wrap.
    fn layout_key(&self) -> (bool, bool, i32, i32) {
        let docked = view::docked(self);
        (
            docked,
            self.settings_open,
            self.width.round() as i32,
            (self.state.font_scale * 100.0).round() as i32,
        )
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::MainOpened(id) => {
                self.main = Some(id);
                self.viewport = None;
                self.row_heights.clear();
                self.follow = Some((self.state.ayah, 0));
                Task::none()
            }
            Message::MiniOpened(id) => {
                self.mini = Some(id);
                Task::none()
            }
            Message::CloseRequested(id) => {
                if Some(id) == self.mini {
                    self.mini = None;
                    if self.main.is_none() && !self.tray {
                        return self.quit();
                    }
                    return window::close(id);
                }
                if Some(id) == self.main {
                    if self.config.close_to_tray && self.tray {
                        self.main = None;
                        self.card = None;
                        self.save_now();
                        return window::close(id);
                    }
                    return self.quit();
                }
                window::close(id)
            }
            Message::Resized(id, size) => {
                if Some(id) == self.main {
                    self.width = size.width;
                }
                Task::none()
            }
            Message::SystemTheme(mode) => {
                self.system_dark = match mode {
                    iced::theme::Mode::Dark => Some(true),
                    iced::theme::Mode::Light => Some(false),
                    iced::theme::Mode::None => None,
                };
                self.palette = theme::palette(self.config.theme, self.system_dark);
                Task::none()
            }

            Message::SurahLoaded(s, r, res) => {
                self.loading = None;
                let current = s == self.state.surah && r == self.state.reciter;
                match res {
                    Ok(text) => {
                        self.surahs.retain(|t| !(t.surah == s && t.reciter == r));
                        self.surahs.push(text);
                        if self.surahs.len() > SURAH_CACHE {
                            self.surahs.remove(0);
                        }
                        if current {
                            return self.ensure_loaded();
                        }
                    }
                    Err(e) => {
                        if current {
                            self.load_error = Some(e);
                            self.want_play = false;
                            return Task::none();
                        }
                    }
                }
                if self.text().is_none() {
                    return self.ensure_loaded();
                }
                Task::none()
            }
            Message::Retry => {
                self.load_error = None;
                self.ensure_loaded()
            }
            Message::AudioLoaded {
                id,
                url,
                now,
                result,
            } => {
                self.fetching_audio.retain(|u| *u != url);
                match result {
                    Ok(bytes) => {
                        self.audio_cache.retain(|(u, _)| *u != url);
                        self.audio_cache.push((url, bytes.clone()));
                        if self.audio_cache.len() > AUDIO_CACHE {
                            self.audio_cache.remove(0);
                        }
                        if now && self.current.is_some_and(|(c, _)| c == id) {
                            self.audio.play(id, bytes.to_vec());
                            if self.play == Play::Paused {
                                self.audio.pause();
                            }
                            return self.preload();
                        }
                    }
                    Err(e) => {
                        if now && self.current.is_some_and(|(c, _)| c == id) {
                            log::warn!("audio: {e:?}");
                            self.audio_error = true;
                            self.stop_playback();
                        }
                    }
                }
                Task::none()
            }
            Message::Audio(ev) => match ev {
                audio::Event::Started(id, d) => {
                    if self.current.is_some_and(|(c, _)| c == id) {
                        self.duration = d;
                        match self.play {
                            Play::Buffering => self.play = Play::Playing,
                            Play::Paused => self.audio.pause(),
                            _ => {}
                        }
                    }
                    Task::none()
                }
                audio::Event::Ended(id) => {
                    if self.current.is_some_and(|(c, _)| c == id) {
                        return self.advance();
                    }
                    Task::none()
                }
                audio::Event::Error(id) => {
                    if self.current.is_some_and(|(c, _)| c == id) {
                        self.audio_error = true;
                        self.stop_playback();
                    }
                    Task::none()
                }
                audio::Event::NoDevice => {
                    self.audio_error = true;
                    self.stop_playback();
                    Task::none()
                }
            },
            Message::TafsirLoaded(s, a, res) => {
                self.tafsir_loading = None;
                match res {
                    Ok(t) => {
                        self.tafsirs.retain(|(k, _)| *k != (s, a));
                        self.tafsirs.push(((s, a), t));
                        if self.tafsirs.len() > TAFSIR_CACHE {
                            self.tafsirs.remove(0);
                        }
                    }
                    Err(e) => self.tafsir_error = Some(((s, a), e)),
                }
                if let Some((ws, wa)) = self.tafsir_wanted.take()
                    && self.card.is_some_and(|c| c.surah == ws && c.ayah == wa)
                {
                    return self.request_tafsir(ws, wa);
                }
                Task::none()
            }

            Message::PlayPause => self.toggle_play(),
            Message::Stop => {
                self.stop_playback();
                Task::none()
            }
            Message::Step(d) => self.step(d),
            Message::SurahStep(d) => {
                let n = (i32::from(self.state.surah) - 1 + d)
                    .rem_euclid(i32::from(model::SURAH_COUNT))
                    + 1;
                let play = self.playing();
                self.open_surah(n as u16, 1, play)
            }
            Message::OpenSurah(n) => {
                let play = self.playing();
                self.open_surah(n, 1, play)
            }
            Message::PickSurah(o) => {
                let play = self.playing();
                self.open_surah(o.n, 1, play)
            }
            Message::SurahFilter(s) => {
                self.surah_filter = s.chars().take(60).collect();
                Task::none()
            }
            Message::ClickAyah(n) => self.play_ayah(n),
            Message::PickReciter(c) => {
                if c.value == self.state.reciter {
                    return Task::none();
                }
                let play = self.playing();
                self.stop_playback();
                self.state.reciter = c.value.to_string();
                self.want_play = play;
                self.dirty();
                self.ensure_loaded()
            }
            Message::CycleRepeat => {
                self.state.repeat = self.state.repeat.next();
                self.dirty();
                self.preload()
            }
            Message::CycleSleep => {
                self.sleep = model::next_sleep(self.sleep);
                self.sleep_ends = match self.sleep {
                    Sleep::Minutes(m) => {
                        Some(Instant::now() + Duration::from_secs(u64::from(m) * 60))
                    }
                    _ => None,
                };
                self.fade = 1.0;
                self.apply_volume();
                Task::none()
            }
            Message::SetAutoNext(on) => {
                self.state.auto_next = on;
                self.dirty();
                self.preload()
            }
            Message::Font(d) => {
                let v = ((self.state.font_scale * 10.0).round() + d as f32) / 10.0;
                self.state.font_scale = v.clamp(0.7, 2.0);
                self.row_heights.clear();
                self.follow = Some((self.state.ayah, 0));
                self.dirty();
                Task::none()
            }
            Message::MarkPage => {
                let page = self.current_page();
                self.record_page(page);
                self.go_to_page(if page >= data::PAGES { 1 } else { page + 1 })
            }
            Message::ContinueTarget => {
                let p = model::next_page(Some(&self.state.reading));
                self.go_to_page(p)
            }

            Message::HoverEnter(n) => {
                self.hovered = Some(n);
                if !self.state.tafsir_hover || self.card.is_some_and(|c| c.pinned || c.by_key) {
                    return Task::none();
                }
                if self
                    .card
                    .is_some_and(|c| c.surah == self.state.surah && c.ayah == n)
                {
                    self.hover_gen += 1;
                    return Task::none();
                }
                self.hover_gen += 1;
                let delay = if self.card.is_some() { 250 } else { 550 };
                Self::later(delay, Message::HoverFire(self.hover_gen, n))
            }
            Message::HoverExit(n) => {
                if self.hovered == Some(n) {
                    self.hovered = None;
                }
                self.hover_gen += 1;
                if self.hover_card() {
                    return Self::later(350, Message::HoverClose(self.hover_gen));
                }
                Task::none()
            }
            Message::HoverFire(g, n) => {
                if g == self.hover_gen && self.state.tafsir_hover {
                    return self.open_card(n, false);
                }
                Task::none()
            }
            Message::HoverClose(g) => {
                if g == self.hover_gen && self.hover_card() && !self.card_hovered {
                    self.card = None;
                }
                Task::none()
            }
            Message::CardEnter => {
                self.card_hovered = true;
                self.hover_gen += 1;
                Task::none()
            }
            Message::CardExit => {
                self.card_hovered = false;
                self.hover_gen += 1;
                if self.hover_card() {
                    return Self::later(350, Message::HoverClose(self.hover_gen));
                }
                Task::none()
            }
            Message::ToggleTafsir => {
                if self
                    .card
                    .is_some_and(|c| c.surah == self.state.surah && c.ayah == self.state.ayah)
                {
                    self.card = None;
                    return Task::none();
                }
                self.open_card(self.state.ayah, true)
            }
            Message::CloseCard => {
                self.card = None;
                self.card_hovered = false;
                Task::none()
            }
            Message::PinCard => {
                if let Some(c) = self.card.as_mut() {
                    c.pinned = !c.pinned;
                    if !c.pinned {
                        c.by_key = false;
                    }
                }
                Task::none()
            }
            Message::MoreEn => {
                if let Some(c) = self.card.as_mut() {
                    c.more_en = !c.more_en;
                }
                Task::none()
            }
            Message::MoreAr => {
                if let Some(c) = self.card.as_mut() {
                    c.more_ar = !c.more_ar;
                }
                Task::none()
            }

            Message::ToggleSettings => {
                self.settings_open = !self.settings_open;
                if !self.settings_open {
                    self.viewport = None;
                    self.follow = Some((self.state.ayah, 0));
                    return Task::none();
                }
                operation::snap_to(SETTINGS_ID, scrollable::RelativeOffset::START)
            }
            Message::SetLang(c) => {
                self.config.language = c.value;
                self.lang = c.value.resolve();
                self.rebuild_options();
                self.config_changed();
                Task::none()
            }
            Message::SetTheme(c) => {
                self.config.theme = c.value;
                self.palette = theme::palette(c.value, self.system_dark);
                self.config_changed();
                Task::none()
            }
            Message::SetQuranFont(c) => {
                self.config.quran_font = c.value;
                self.row_heights.clear();
                self.config_changed();
                Task::none()
            }
            Message::SetVolume(v) => {
                self.config.volume = v.clamp(0.0, 1.0);
                self.apply_volume();
                self.config_changed();
                Task::none()
            }
            Message::SetTarget(n) => {
                self.state.target = n.clamp(1, 60);
                self.dirty();
                Task::none()
            }
            Message::ResetToday => {
                self.state.reading = model::Reading {
                    day: self.today.clone(),
                    pages: Vec::new(),
                    last_page: self.state.reading.last_page,
                };
                self.state.history.remove(&self.today);
                self.dirty();
                Task::none()
            }
            Message::SetTafsirHover(on) => {
                self.state.tafsir_hover = on;
                self.dirty();
                Task::none()
            }
            Message::SetCloseToTray(on) => {
                self.config.close_to_tray = on;
                self.config_changed();
                Task::none()
            }
            Message::SetReminders(on) => {
                self.state.reminders.enabled = on;
                self.schedule_reminder();
                self.dirty();
                Task::none()
            }
            Message::NewTime(s) => {
                self.new_time = s
                    .chars()
                    .filter(|c| c.is_ascii_digit() || *c == ':')
                    .take(5)
                    .collect();
                Task::none()
            }
            Message::AddTime => {
                if let Some(m) = model::parse_time(self.new_time.trim()) {
                    let mut times = self.state.reminders.times.clone();
                    times.push(model::format_time(m));
                    self.state.reminders.times = model::normalize_times(&times);
                    self.new_time.clear();
                    self.schedule_reminder();
                    self.dirty();
                }
                Task::none()
            }
            Message::RemoveTime(i) => {
                if i < self.state.reminders.times.len() {
                    self.state.reminders.times.remove(i);
                    self.schedule_reminder();
                    self.dirty();
                }
                Task::none()
            }
            Message::ToggleDay(i) => {
                if let Some(d) = self.state.reminders.days.get_mut(i) {
                    *d = !*d;
                    self.schedule_reminder();
                    self.dirty();
                }
                Task::none()
            }
            Message::SetReminderText(s) => {
                self.state.reminders.message = model::clean_message(&s);
                self.dirty();
                Task::none()
            }
            Message::SetSkipWhenDone(on) => {
                self.state.reminders.skip_when_done = on;
                self.dirty();
                Task::none()
            }
            Message::SetKahf(on) => {
                self.state.reminders.kahf = on;
                self.dirty();
                Task::none()
            }
            Message::TestReminder => {
                self.remind(true);
                Task::none()
            }

            Message::Key(ev) => self.on_key(ev),
            Message::Tick => {
                if let Some(ms) = self.sleep_remaining_ms() {
                    self.fade = model::sleep_fade(ms);
                    self.apply_volume();
                    if ms <= 0 {
                        self.stop_playback();
                        self.sleep = Sleep::Off;
                        self.sleep_ends = None;
                        self.fade = 1.0;
                        self.apply_volume();
                    }
                }
                if self.save_at.is_some_and(|t| Instant::now() >= t) {
                    self.save_now();
                }
                Task::none()
            }
            Message::SlowTick => {
                let today = model::day_key(Local::now().date_naive());
                if today != self.today {
                    self.today = today;
                    self.schedule_reminder();
                }
                if self
                    .next_reminder
                    .is_some_and(|at| Local::now().naive_local() >= at)
                {
                    self.remind(false);
                    self.schedule_reminder();
                } else if self.next_reminder.is_none() && self.state.reminders.enabled {
                    self.schedule_reminder();
                }
                if self.save_at.is_some_and(|t| Instant::now() >= t) {
                    self.save_now();
                }
                Task::none()
            }
            Message::External(e) => match e {
                Ext::Show => self.show_main(),
                Ext::Mini => self.toggle_mini(),
                Ext::PlayPause => self.toggle_play(),
                Ext::Next => self.step(1),
                Ext::Prev => self.step(-1),
                Ext::Stop => {
                    self.stop_playback();
                    Task::none()
                }
                Ext::Quit => self.quit(),
            },
            Message::ToggleMini => self.toggle_mini(),
            Message::ShowMain => self.show_main(),
            Message::RowSize(n, size) => {
                let old = self.row_heights.insert(n, size.height);
                if old.is_none_or(|h| (h - size.height).abs() > 0.5) && self.follow.is_some() {
                    return self.scroll_task();
                }
                Task::none()
            }
            Message::Refollow(ayah) => {
                self.follow = Some((ayah, 0));
                self.scroll_task()
            }
            Message::HeaderSize(size) => {
                self.header_h = size.height;
                Task::none()
            }
            Message::Scrolled(vp) => {
                let first = self.viewport.is_none();
                let moved = self
                    .viewport
                    .is_some_and(|old| old.absolute_offset() != vp.absolute_offset());
                self.viewport = Some(vp);
                // An unpinned hover card belongs next to its ayah: scrolling
                // away closes it, unless the pointer is on it.
                if moved && self.follow.is_none() && self.hover_card() && !self.card_hovered {
                    self.card = None;
                }
                if first || self.follow.is_some() {
                    return Task::batch([self.scroll_task(), self.card_task()]);
                }
                Task::none()
            }
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            keyboard::listen().map(Message::Key),
            window::close_requests().map(Message::CloseRequested),
            window::resize_events().map(|(id, s)| Message::Resized(id, s)),
            Subscription::run(audio_events),
            Subscription::run(external_events),
            iced::time::every(Duration::from_secs(30)).map(|_| Message::SlowTick),
        ];
        if self.started() || self.sleep_ends.is_some() || self.save_at.is_some() {
            let every = if self.started() { 100 } else { 500 };
            subs.push(iced::time::every(Duration::from_millis(every)).map(|_| Message::Tick));
        }
        if self.config.theme == ThemeChoice::Auto {
            subs.push(iced::system::theme_changes().map(Message::SystemTheme));
        }
        Subscription::batch(subs)
    }

    pub fn title(&self, id: window::Id) -> String {
        if Some(id) == self.mini {
            self.t("mini.title")
        } else {
            self.t("title")
        }
    }
}

fn audio_events() -> impl futures::Stream<Item = Message> {
    use futures::StreamExt;
    futures::stream::iter(audio::take_events())
        .flatten()
        .map(Message::Audio)
}

fn external_events() -> impl futures::Stream<Item = Message> {
    use futures::StreamExt;
    ext::stream().map(Message::External)
}

/// "Play (Space)" → "Play".
fn strip_key(s: &str) -> String {
    match s.rfind(" (") {
        Some(i) if s.ends_with(')') => s[..i].to_string(),
        _ => s.to_string(),
    }
}

/// A desktop notification. With `action`, clicking it opens the reader
/// (where the platform supports actions).
pub fn notify(summary: &str, body: &str, action: Option<String>) {
    let mut n = notify_rust::Notification::new();
    n.summary(summary).body(body).appname("Quran");
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        n.icon("accessories-dictionary");
        if let Some(a) = &action {
            n.action("default", a).action("open", a);
        }
        let n = n.clone();
        let wants_action = action.is_some();
        std::thread::spawn(move || match n.show() {
            Ok(h) if wants_action => h.wait_for_action(|a| {
                if a == "default" || a == "open" {
                    ext::send(Ext::Show);
                }
            }),
            Ok(_) => {}
            Err(e) => log::warn!("notification: {e}"),
        });
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    {
        let _ = action;
        let n = n.clone();
        std::thread::spawn(move || {
            if let Err(e) = n.show() {
                log::warn!("notification: {e}");
            }
        });
    }
}

pub fn view(app: &App, id: window::Id) -> iced::Element<'_, Message> {
    if Some(id) == app.mini {
        view::mini(app)
    } else {
        view::main(app)
    }
}

pub fn theme(app: &App, _id: window::Id) -> iced::Theme {
    app.palette.theme()
}

/// The app id names the window for Wayland compositors and X11 window rules.
fn platform() -> window::settings::PlatformSpecific {
    #[cfg(target_os = "linux")]
    {
        window::settings::PlatformSpecific {
            application_id: "io.github.youssofashraf.quran".to_string(),
            ..Default::default()
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        window::settings::PlatformSpecific::default()
    }
}
