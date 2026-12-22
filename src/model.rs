//! Pure logic, ported from `Model.js` of Quran for Omarchy: reciters,
//! validation, parsing the api.alquran.cloud response, moving between ayat,
//! the sleep timer, mushaf pages, today's target and reminders.
//!
//! Nothing here touches the network, the clock or the disk, so all of it is
//! unit tested (see the tests at the bottom and `tests/model.rs`).

use std::collections::BTreeMap;
use std::sync::LazyLock;

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime};
use regex::Regex;
use serde_json::Value;

use crate::data::{self, PAGE_START, PAGES};

pub const API: &str = "https://api.alquran.cloud/v1/surah/";
pub const AUDIO_PREFIX: &str = "https://cdn.islamic.network/quran/audio/";
pub const SURAH_COUNT: u16 = 114;
/// al-Baqarah, the longest surah.
pub const MAX_AYAT: u16 = 286;
/// The longest ayah is ~1300 characters; anything past this is not an ayah.
pub const MAX_TEXT: usize = 4000;

/// A verse-by-verse reciter on api.alquran.cloud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reciter {
    pub id: &'static str,
    pub ar: &'static str,
    pub en: &'static str,
}

/// Only these identifiers are ever put in a URL, so a setting or a saved
/// state can't steer the request elsewhere.
pub static RECITERS: [Reciter; 20] = [
    Reciter {
        id: "ar.alafasy",
        ar: "مشاري العفاسي",
        en: "Mishary Alafasy",
    },
    Reciter {
        id: "ar.abdulsamad",
        ar: "عبد الباسط عبد الصمد",
        en: "Abdul Basit Abdul Samad",
    },
    Reciter {
        id: "ar.abdulbasitmurattal",
        ar: "عبد الباسط (مرتل)",
        en: "Abdul Basit (Murattal)",
    },
    Reciter {
        id: "ar.husary",
        ar: "محمود خليل الحصري",
        en: "Mahmoud Khalil Al-Husary",
    },
    Reciter {
        id: "ar.husarymujawwad",
        ar: "الحصري (المجود)",
        en: "Al-Husary (Mujawwad)",
    },
    Reciter {
        id: "ar.minshawi",
        ar: "محمد صديق المنشاوي",
        en: "Muhammad Siddiq Al-Minshawi",
    },
    Reciter {
        id: "ar.minshawimujawwad",
        ar: "المنشاوي (المجود)",
        en: "Al-Minshawi (Mujawwad)",
    },
    Reciter {
        id: "ar.abdurrahmaansudais",
        ar: "عبد الرحمن السديس",
        en: "Abdurrahman As-Sudais",
    },
    Reciter {
        id: "ar.saoodshuraym",
        ar: "سعود الشريم",
        en: "Saud Ash-Shuraim",
    },
    Reciter {
        id: "ar.mahermuaiqly",
        ar: "ماهر المعيقلي",
        en: "Maher Al-Muaiqly",
    },
    Reciter {
        id: "ar.shaatree",
        ar: "أبو بكر الشاطري",
        en: "Abu Bakr Ash-Shatri",
    },
    Reciter {
        id: "ar.ahmedajamy",
        ar: "أحمد بن علي العجمي",
        en: "Ahmed Al-Ajamy",
    },
    Reciter {
        id: "ar.hudhaify",
        ar: "علي الحذيفي",
        en: "Ali Al-Hudhaifi",
    },
    Reciter {
        id: "ar.muhammadayyoub",
        ar: "محمد أيوب",
        en: "Muhammad Ayyub",
    },
    Reciter {
        id: "ar.muhammadjibreel",
        ar: "محمد جبريل",
        en: "Muhammad Jibreel",
    },
    Reciter {
        id: "ar.abdullahbasfar",
        ar: "عبد الله بصفر",
        en: "Abdullah Basfar",
    },
    Reciter {
        id: "ar.hanirifai",
        ar: "هاني الرفاعي",
        en: "Hani Ar-Rifai",
    },
    Reciter {
        id: "ar.ibrahimakhbar",
        ar: "إبراهيم الأخضر",
        en: "Ibrahim Al-Akhdar",
    },
    Reciter {
        id: "ar.aymanswoaid",
        ar: "أيمن سويد",
        en: "Ayman Suwaid",
    },
    Reciter {
        id: "ar.parhizgar",
        ar: "شهريار پرهيزگار",
        en: "Shahriar Parhizgar",
    },
];

pub const DEFAULT_RECITER: &str = "ar.alafasy";

pub fn is_reciter(id: &str) -> bool {
    RECITERS.iter().any(|r| r.id == id)
}

/// The reciter with this id, or the first one.
pub fn reciter(id: &str) -> &'static Reciter {
    RECITERS.iter().find(|r| r.id == id).unwrap_or(&RECITERS[0])
}

pub fn reciter_name(id: &str, arabic: bool) -> &'static str {
    let r = reciter(id);
    if arabic { r.ar } else { r.en }
}

pub fn is_surah(n: i64) -> bool {
    (1..=i64::from(SURAH_COUNT)).contains(&n)
}

pub fn clamp_surah(n: i64) -> u16 {
    if is_surah(n) { n as u16 } else { 1 }
}

/// The one URL for a surah's text and audio links: both parts are checked,
/// never free text. `None` when either is off.
pub fn surah_url(surah: i64, reciter_id: &str) -> Option<String> {
    if !is_surah(surah) || !is_reciter(reciter_id) {
        return None;
    }
    Some(format!("{API}{surah}/{reciter_id}"))
}

static AUDIO_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9:/._-]+\.mp3$").unwrap());

/// Audio links are only accepted on the Islamic Network CDN, over HTTPS,
/// with a plain path.
pub fn is_audio_url(u: &str) -> bool {
    u.len() < 300 && u.starts_with(AUDIO_PREFIX) && AUDIO_RE.is_match(u)
}

static BASMALA_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^بِّ?سْمِ$").unwrap());

/// Surahs 2–8 and 10–114 carry the basmala at the start of their first ayah
/// in this text. It's shown once above the surah instead, so the first ayah
/// reads as numbered in the mushaf.
pub fn strip_basmala(text: &str, surah: u16) -> String {
    if surah == 1 || surah == 9 {
        return text.to_string();
    }
    let words: Vec<&str> = text.split(' ').collect();
    if words.len() > 4 && BASMALA_RE.is_match(words[0]) {
        return words[4..].join(" ");
    }
    text.to_string()
}

pub fn shows_basmala(surah: u16) -> bool {
    surah != 1 && surah != 9
}

fn is_control(c: char) -> bool {
    (c as u32) < 0x20 || c == '\u{7f}'
}

/// Drops byte-order marks, turns control characters into spaces, trims.
pub fn clean_text(t: &str) -> String {
    t.chars()
        .filter(|&c| c != '\u{feff}')
        .map(|c| if is_control(c) { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

/// One ayah of a loaded surah.
#[derive(Debug, Clone, PartialEq)]
pub struct Ayah {
    pub n: u16,
    pub text: String,
    pub audio: String,
    pub sajda: bool,
}

/// A surah's text and audio links for one reciter.
#[derive(Debug, Clone, PartialEq)]
pub struct SurahText {
    pub surah: u16,
    pub reciter: String,
    pub ayat: Vec<Ayah>,
}

/// Why a surah response was turned down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurahError {
    Parse,
    Shape,
    Surah,
    Count,
    Ayah,
    Audio,
}

/// JavaScript truthiness, for fields that are either `false` or an object.
pub(crate) fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn as_int(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.fract() == 0.0 && f.abs() < 1e15)
                .map(|f| f as i64)
        }),
        _ => None,
    }
}

/// Turns the API's JSON into a [`SurahText`], or an error when it isn't the
/// surah that was asked for.
pub fn parse_surah(raw: &str, surah: u16, reciter_id: &str) -> Result<SurahText, SurahError> {
    let doc: Value = serde_json::from_str(raw).map_err(|_| SurahError::Parse)?;
    let ok = as_int(&doc["code"]) == Some(200) && doc["data"]["ayahs"].is_array();
    if !ok {
        return Err(SurahError::Shape);
    }
    let d = &doc["data"];
    if as_int(&d["number"]) != Some(i64::from(surah)) {
        return Err(SurahError::Surah);
    }
    let ayahs = d["ayahs"].as_array().ok_or(SurahError::Shape)?;
    if ayahs.is_empty() || ayahs.len() > usize::from(MAX_AYAT) {
        return Err(SurahError::Count);
    }
    let mut ayat = Vec::with_capacity(ayahs.len());
    for (i, a) in ayahs.iter().enumerate() {
        let n = i as i64 + 1;
        let text = a["text"].as_str();
        let good = a.is_object()
            && as_int(&a["numberInSurah"]) == Some(n)
            && text.is_some_and(|t| t.encode_utf16().count() <= MAX_TEXT);
        if !good {
            return Err(SurahError::Ayah);
        }
        let audio = a["audio"].as_str().unwrap_or("");
        if !is_audio_url(audio) {
            return Err(SurahError::Audio);
        }
        let mut text = clean_text(text.unwrap_or(""));
        if i == 0 {
            text = strip_basmala(&text, surah);
        }
        ayat.push(Ayah {
            n: n as u16,
            text,
            audio: audio.to_string(),
            sajda: truthy(&a["sajda"]),
        });
    }
    Ok(SurahText {
        surah,
        reciter: reciter_id.to_string(),
        ayat,
    })
}

/// Western digits to Arabic-Indic, for ayah numbers and the Arabic interface.
pub fn arabic_digits(s: impl ToString) -> String {
    s.to_string()
        .chars()
        .map(|c| match c.to_digit(10) {
            Some(d) => char::from_u32(0x0660 + d).unwrap_or(c),
            None => c,
        })
        .collect()
}

/// Where a recitation goes after an ayah.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    Off,
    Surah,
    Ayah,
}

impl Repeat {
    pub fn next(self) -> Self {
        match self {
            Repeat::Off => Repeat::Surah,
            Repeat::Surah => Repeat::Ayah,
            Repeat::Ayah => Repeat::Off,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Repeat::Off => "off",
            Repeat::Surah => "surah",
            Repeat::Ayah => "ayah",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "off" => Some(Repeat::Off),
            "surah" => Some(Repeat::Surah),
            "ayah" => Some(Repeat::Ayah),
            _ => None,
        }
    }
}

/// A position in the mushaf.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pos {
    pub surah: u16,
    pub ayah: u16,
}

/// Where to go after `ayah` (of `count`) finishes: the same ayah again, the
/// start of the surah again, the next surah when auto-next is on (an-Nas
/// wraps round to al-Fatiha, a whole khatma), or nothing.
pub fn after(surah: u16, ayah: u16, count: u16, repeat: Repeat, auto_next: bool) -> Option<Pos> {
    if repeat == Repeat::Ayah {
        return Some(Pos { surah, ayah });
    }
    if ayah < count {
        return Some(Pos {
            surah,
            ayah: ayah + 1,
        });
    }
    if repeat == Repeat::Surah {
        return Some(Pos { surah, ayah: 1 });
    }
    if auto_next {
        return Some(Pos {
            surah: if surah < SURAH_COUNT { surah + 1 } else { 1 },
            ayah: 1,
        });
    }
    None
}

// ---------- Sleep timer ----------

/// Off, a number of minutes, or stop when the current surah ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sleep {
    Off,
    Minutes(u32),
    SurahEnd,
}

pub const SLEEP_STEPS: [Sleep; 7] = [
    Sleep::Off,
    Sleep::Minutes(15),
    Sleep::Minutes(30),
    Sleep::Minutes(45),
    Sleep::Minutes(60),
    Sleep::Minutes(90),
    Sleep::SurahEnd,
];
pub const SLEEP_FADE_MS: i64 = 20_000;

pub fn next_sleep(current: Sleep) -> Sleep {
    let i = SLEEP_STEPS.iter().position(|s| *s == current);
    SLEEP_STEPS[i.map_or(0, |i| (i + 1) % SLEEP_STEPS.len())]
}

/// Volume factor while the timer runs out: full until the last 20 seconds,
/// then down to silence.
pub fn sleep_fade(remaining_ms: i64) -> f32 {
    if remaining_ms >= SLEEP_FADE_MS {
        return 1.0;
    }
    (remaining_ms as f32 / SLEEP_FADE_MS as f32).max(0.0)
}

/// "m:ss", rounding up to the next second.
pub fn format_countdown(ms: i64) -> String {
    let s = (ms.max(0) + 999) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

// ---------- Pages and today's target ----------

/// The mushaf page (1–604) that `(surah, ayah)` is on.
pub fn page_of(surah: u16, ayah: u16) -> u16 {
    page_of_in(&PAGE_START, surah, ayah)
}

/// [`page_of`] over any table of page starts, for tests.
pub fn page_of_in(table: &[(u8, u16)], surah: u16, ayah: u16) -> u16 {
    let (mut lo, mut hi) = (0usize, table.len() - 1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let (s, a) = table[mid];
        let s = u16::from(s);
        if s < surah || (s == surah && a <= ayah) {
            lo = mid
        } else {
            hi = mid - 1
        }
    }
    lo as u16 + 1
}

/// Where page `p` starts.
pub fn page_start(p: u16) -> Pos {
    let (s, a) = PAGE_START[usize::from(p.clamp(1, PAGES)) - 1];
    Pos {
        surah: u16::from(s),
        ayah: a,
    }
}

/// The ayah after `(surah, ayah)` in the mushaf, or `None` after an-Nas.
pub fn next_in_mushaf(surah: u16, ayah: u16, count: u16) -> Option<Pos> {
    if ayah < count {
        return Some(Pos {
            surah,
            ayah: ayah + 1,
        });
    }
    if surah < SURAH_COUNT {
        return Some(Pos {
            surah: surah + 1,
            ayah: 1,
        });
    }
    None
}

/// Whether `(surah, ayah)` is the last ayah on its page: finishing it
/// finishes the page.
pub fn ends_page(surah: u16, ayah: u16, count: u16) -> bool {
    match next_in_mushaf(surah, ayah, count) {
        None => true,
        Some(nx) => page_of(nx.surah, nx.ayah) != page_of(surah, ayah),
    }
}

pub fn day_key(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

static DAY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").unwrap());

pub fn is_day_key(k: &str) -> bool {
    DAY_RE.is_match(k)
}

/// Today's reading progress.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    pub day: String,
    pub pages: Vec<u16>,
    pub last_page: u16,
}

/// Day key to pages read that day.
pub type History = BTreeMap<String, u16>;

/// Today's pages read, from saved reading progress (empty on a new day).
pub fn pages_today<'a>(reading: &'a Reading, today: &str) -> &'a [u16] {
    if reading.day == today {
        &reading.pages
    } else {
        &[]
    }
}

/// What [`record_page`] returns.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorded {
    pub reading: Reading,
    pub history: History,
    /// The page wasn't read today before.
    pub fresh: bool,
    /// This page just met today's target.
    pub reached_target: bool,
}

/// Records `page` as read today. History keeps the last 60 days.
pub fn record_page(
    reading: &Reading,
    history: &History,
    today: &str,
    page: u16,
    target: u16,
) -> Recorded {
    let mut pages = pages_today(reading, today).to_vec();
    let fresh = !pages.contains(&page);
    if fresh {
        pages.push(page);
    }
    let mut keys: Vec<&String> = history.keys().filter(|k| is_day_key(k)).collect();
    keys.sort();
    let skip = keys.len().saturating_sub(59);
    let mut h: History = keys[skip..]
        .iter()
        .map(|k| ((*k).clone(), history[*k]))
        .collect();
    h.insert(today.to_string(), pages.len() as u16);
    let count = pages.len();
    Recorded {
        reading: Reading {
            day: today.to_string(),
            pages,
            last_page: page,
        },
        history: h,
        fresh,
        reached_target: fresh && count == usize::from(target),
    }
}

pub fn previous_day(k: &str) -> String {
    match NaiveDate::parse_from_str(k, "%Y-%m-%d") {
        Ok(d) => day_key(d - Duration::days(1)),
        Err(_) => String::new(),
    }
}

/// Days in a row the target was met, ending today (or yesterday, when
/// today's target isn't met yet, so the streak doesn't look lost in the morning).
pub fn streak(history: &History, today: &str, target: u16) -> u32 {
    let met = |d: &str| history.get(d).copied().unwrap_or(0) >= target;
    let mut day = if met(today) {
        today.to_string()
    } else {
        previous_day(today)
    };
    let mut n = 0;
    while met(&day) && n < 3650 {
        n += 1;
        day = previous_day(&day);
    }
    n
}

/// The page to carry on from for the target: the one after the last page read.
pub fn next_page(reading: Option<&Reading>) -> u16 {
    let last = reading.map_or(0, |r| r.last_page);
    if last >= PAGES { 1 } else { last + 1 }
}

// ---------- Reminders ----------

static TIME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([01]?\d|2[0-3]):([0-5]\d)$").unwrap());

/// "HH:MM" to minutes after midnight.
pub fn parse_time(t: &str) -> Option<u16> {
    let c = TIME_RE.captures(t.trim())?;
    Some(c[1].parse::<u16>().ok()? * 60 + c[2].parse::<u16>().ok()?)
}

pub fn format_time(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// Valid, unique, sorted "HH:MM" times, at most 8.
pub fn normalize_times<S: AsRef<str>>(list: &[S]) -> Vec<String> {
    let mut out: Vec<u16> = Vec::new();
    for t in list {
        if out.len() >= 8 {
            break;
        }
        if let Some(m) = parse_time(t.as_ref())
            && !out.contains(&m)
        {
            out.push(m);
        }
    }
    out.sort_unstable();
    out.into_iter().map(format_time).collect()
}

/// When the next reminder is due after `now` (local time), or `None`.
/// `days` is seven booleans, Sunday first.
pub fn next_reminder<S: AsRef<str>>(
    now: NaiveDateTime,
    times: &[S],
    days: &[bool; 7],
) -> Option<NaiveDateTime> {
    let mins: Vec<u16> = normalize_times(times)
        .iter()
        .filter_map(|t| parse_time(t))
        .collect();
    if mins.is_empty() || !days.contains(&true) {
        return None;
    }
    for d in 0..8 {
        let day = now.date() + Duration::days(d);
        if !days[day.weekday().num_days_from_sunday() as usize] {
            continue;
        }
        for &m in &mins {
            let at = day.and_time(NaiveTime::from_hms_opt(
                u32::from(m / 60),
                u32::from(m % 60),
                0,
            )?);
            if at > now {
                return Some(at);
            }
        }
    }
    None
}

/// A reminder message: no control characters, at most 200 characters.
pub fn clean_message(m: &str) -> String {
    m.chars()
        .map(|c| if is_control(c) { ' ' } else { c })
        .take(200)
        .collect()
}

// ---------- Names and search ----------

/// Removes Arabic diacritics and Quranic annotation marks and folds the alef
/// forms, so "سُورَةُ ٱلْفَاتِحَةِ" matches "سورة الفاتحة".
pub fn strip_marks(s: &str) -> String {
    s.chars()
        .filter(|&c| {
            let u = c as u32;
            !((0x064B..=0x0670).contains(&u)
                || u == 0x065F
                || (0x06D6..=0x06ED).contains(&u)
                || u == 0x0640)
        })
        .map(|c| {
            if matches!(c, 'ٱ' | 'أ' | 'إ' | 'آ') {
                'ا'
            } else {
                c
            }
        })
        .collect()
}

/// The surah's name without "سورة", diacritics removed.
pub fn plain_arabic_name(n: u16) -> String {
    let s = strip_marks(data::surah(n).arabic);
    s.strip_prefix("سورة ").map(str::to_string).unwrap_or(s)
}

/// Whether surah `n` matches a search, by number, Arabic name (with or
/// without diacritics) or transliterated name.
pub fn surah_matches(n: u16, query: &str) -> bool {
    let q = strip_marks(&query.trim().to_lowercase());
    if q.is_empty() {
        return true;
    }
    let s = data::surah(n);
    let hay = format!(
        "{} {} {} {}",
        n,
        s.name.to_lowercase(),
        plain_arabic_name(n),
        s.meaning.to_lowercase()
    );
    // Searching "baqara" should also find "Al-Baqara" typed as "al baqara".
    let fold = |x: &str| x.replace(['-', '\''], " ");
    hay.contains(&q) || fold(&hay).contains(&fold(&q))
}

// ---------- Saved state ----------

/// Reading reminders.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminders {
    pub enabled: bool,
    pub times: Vec<String>,
    /// Sunday first.
    pub days: [bool; 7],
    pub message: String,
    /// No reminder once today's target is met.
    pub skip_when_done: bool,
    /// On Fridays, suggest al-Kahf.
    pub kahf: bool,
}

/// Everything remembered between runs, as `state.json`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub surah: u16,
    pub ayah: u16,
    pub reciter: String,
    pub repeat: Repeat,
    pub auto_next: bool,
    pub font_scale: f32,
    pub target: u16,
    pub tafsir_hover: bool,
    pub reading: Reading,
    pub history: History,
    pub reminders: Reminders,
}

impl Default for State {
    fn default() -> Self {
        State {
            surah: 1,
            ayah: 1,
            reciter: DEFAULT_RECITER.to_string(),
            repeat: Repeat::Off,
            auto_next: true,
            font_scale: 1.0,
            target: 5,
            tafsir_hover: true,
            reading: Reading::default(),
            history: History::new(),
            reminders: Reminders {
                enabled: false,
                times: vec!["20:00".to_string()],
                days: [true; 7],
                message: String::new(),
                skip_when_done: true,
                kahf: true,
            },
        }
    }
}

fn whole_in(v: &Value, lo: f64, hi: f64) -> Option<i64> {
    let f = v.as_f64()?;
    (f >= lo && f <= hi).then(|| f.floor() as i64)
}

/// Validates saved state (any JSON); anything off falls back to its default.
/// Reads the plugin's version 1 and 2 files too.
pub fn adopt_state(s: &Value) -> State {
    let mut out = State::default();
    let Some(obj) = s.as_object() else { return out };
    let get = |k: &str| obj.get(k).unwrap_or(&Value::Null);

    if let Some(n) = as_int(get("surah")).filter(|n| is_surah(*n)) {
        out.surah = n as u16;
    }
    if let Some(a) = whole_in(get("ayah"), 1.0, f64::from(MAX_AYAT)) {
        out.ayah = a as u16;
    }
    if let Some(r) = get("reciter").as_str().filter(|r| is_reciter(r)) {
        out.reciter = r.to_string();
    }
    match get("repeat").as_str() {
        Some("continue") => out.auto_next = true,
        Some("stop") => out.auto_next = false,
        Some(r) => {
            if let Some(r) = Repeat::parse(r) {
                out.repeat = r;
            }
        }
        None => {}
    }
    if let Some(b) = get("autoNext").as_bool() {
        out.auto_next = b;
    }
    if let Some(f) = get("fontScale")
        .as_f64()
        .filter(|f| (0.7..=2.0).contains(f))
    {
        out.font_scale = ((f * 10.0).round() / 10.0) as f32;
    }
    if let Some(t) = whole_in(get("target"), 1.0, 60.0) {
        out.target = t as u16;
    }
    if let Some(b) = get("tafsirHover").as_bool() {
        out.tafsir_hover = b;
    }

    let r = get("reading");
    let last_page = whole_in(&r["lastPage"], 0.0, f64::from(PAGES)).unwrap_or(0) as u16;
    match (
        r["day"].as_str().filter(|d| is_day_key(d)),
        r["pages"].as_array(),
    ) {
        (Some(day), Some(pages)) => {
            let mut ps: Vec<u16> = Vec::new();
            for p in pages {
                if let Some(p) = as_int(p).filter(|p| (1..=i64::from(PAGES)).contains(p))
                    && !ps.contains(&(p as u16))
                    && ps.len() < usize::from(PAGES)
                {
                    ps.push(p as u16);
                }
            }
            out.reading = Reading {
                day: day.to_string(),
                pages: ps,
                last_page,
            };
        }
        _ => {
            if r.is_object() {
                out.reading.last_page = last_page;
            }
        }
    }

    if let Some(h) = get("history").as_object() {
        let mut keys: Vec<&String> = h.keys().filter(|k| is_day_key(k)).collect();
        keys.sort();
        for k in &keys[keys.len().saturating_sub(60)..] {
            if let Some(v) = whole_in(&h[*k], 0.0, f64::from(PAGES)) {
                out.history.insert((*k).clone(), v as u16);
            }
        }
    }

    if let Some(m) = get("reminders").as_object() {
        let rm = &mut out.reminders;
        if let Some(b) = m.get("enabled").and_then(Value::as_bool) {
            rm.enabled = b;
        }
        if let Some(t) = m.get("times").and_then(Value::as_array) {
            let list: Vec<&str> = t.iter().map(|v| v.as_str().unwrap_or("")).collect();
            rm.times = normalize_times(&list);
        }
        if let Some(d) = m
            .get("days")
            .and_then(Value::as_array)
            .filter(|d| d.len() == 7)
        {
            for (i, v) in d.iter().enumerate() {
                rm.days[i] = v.as_bool() == Some(true);
            }
        }
        rm.message = clean_message(m.get("message").and_then(Value::as_str).unwrap_or(""));
        if let Some(b) = m.get("skipWhenDone").and_then(Value::as_bool) {
            rm.skip_when_done = b;
        }
        if let Some(b) = m.get("kahf").and_then(Value::as_bool) {
            rm.kahf = b;
        }
    }
    out
}
