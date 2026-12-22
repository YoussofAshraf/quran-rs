//! Tafseer for one ayah, from api.quran.com v4, ported from `Model.js`.
//!
//! Trusted works only, fetched only for the ayah asked for:
//! - Tafsir al-Muyassar (King Fahd Complex), Arabic — resource 16
//! - Saheeh International, English translation of the ayah — translation 20
//! - Tafsir Ibn Kathir, the Arabic original — resource 14
//! - Tafsir Ibn Kathir (abridged, Darussalam), English — resource 169
//!
//! plus the word-by-word meanings. Every English part has its Arabic
//! counterpart. All HTML becomes plain text here; nothing remote is ever
//! rendered as markup.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::model::{MAX_AYAT, is_surah};

pub const TAFSIR_API: &str = "https://api.quran.com/api/v4/";
pub const TAFSIR_MUYASSAR: i64 = 16;
pub const TAFSIR_KATHIR: i64 = 169;
pub const TAFSIR_KATHIR_AR: i64 = 14;
pub const TRANSLATION_SAHIH: i64 = 20;
/// Ibn Kathir runs to ~15,000 characters an ayah in English, ~30,000 in Arabic.
pub const MAX_TAFSIR: usize = 60_000;
/// The longest ayah (2:282) has 128 words.
pub const MAX_WORDS: usize = 200;

pub fn is_ayah(surah: i64, ayah: i64, count: i64) -> bool {
    is_surah(surah) && (1..=i64::from(MAX_AYAT)).contains(&count) && (1..=count).contains(&ayah)
}

/// The four URLs for one ayah, built only from numbers, or empty when it
/// isn't an ayah.
pub fn tafsir_urls(surah: i64, ayah: i64, count: i64) -> Vec<String> {
    if !is_ayah(surah, ayah, count) {
        return Vec::new();
    }
    let key = format!("{surah}:{ayah}");
    vec![
        format!(
            "{TAFSIR_API}verses/by_key/{key}?words=true&word_fields=text_uthmani&translations={TRANSLATION_SAHIH}"
        ),
        format!("{TAFSIR_API}tafsirs/{TAFSIR_MUYASSAR}/by_ayah/{key}"),
        format!("{TAFSIR_API}tafsirs/{TAFSIR_KATHIR}/by_ayah/{key}"),
        format!("{TAFSIR_API}tafsirs/{TAFSIR_KATHIR_AR}/by_ayah/{key}"),
    ]
}

/// First `n` characters (JavaScript's `slice` counts UTF-16 units; for the
/// texts here, all in the BMP, that is the same as characters).
fn take_chars(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

static ENTITY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&(#x[0-9a-fA-F]{1,6}|#[0-9]{1,7}|[a-zA-Z]{2,8});").unwrap());

pub fn decode_entities(s: &str) -> String {
    ENTITY_RE
        .replace_all(s, |c: &regex::Captures| {
            let e = &c[1];
            if let Some(num) = e.strip_prefix('#') {
                let code = match num.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => num.parse::<u32>().ok(),
                };
                return match code
                    .filter(|&c| c > 31 && c != 127)
                    .and_then(char::from_u32)
                {
                    Some(ch) => ch.to_string(),
                    None => " ".to_string(),
                };
            }
            match e {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" => "'",
                "nbsp" => " ",
                _ => return c[0].to_string(),
            }
            .to_string()
        })
        .into_owned()
}

/// Control characters to spaces, runs of white space to one, trimmed.
pub fn squash(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        if c.is_whitespace() || (c as u32) < 0x20 || c == '\u{7f}' {
            space = true;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c);
        }
    }
    out
}

// Rust's regex has no backreferences, so `<(sup|script|style)…</\1>` is three.
static DROP_RES: LazyLock<[Regex; 3]> = LazyLock::new(|| {
    ["sup", "script", "style"]
        .map(|t| Regex::new(&format!(r"(?is)<{t}\b[^>]*>.*?</{t}\s*>")).unwrap())
});
static TAG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());
static HEAD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<\s*h[1-6]\b[^>]*>").unwrap());
static BREAK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)<\s*/\s*(h[1-6]|p|div|li|blockquote)\s*>|<\s*br\s*/?\s*>|<\s*(p|div|li|blockquote)\b[^>]*>").unwrap()
});

fn drop_hidden(s: &str) -> String {
    let mut s = s.to_string();
    for re in DROP_RES.iter() {
        s = re.replace_all(&s, "").into_owned();
    }
    s
}

/// HTML to one line of plain text: footnote marks dropped, tags removed,
/// entities decoded, at most `max` characters.
pub fn plain_text(html: &str, max: usize) -> String {
    let s = drop_hidden(take_chars(html, MAX_TAFSIR * 2));
    let s = TAG_RE.replace_all(&s, "");
    take_chars(&squash(&decode_entities(&s)), max).to_string()
}

fn plain_value(v: &Value, max: usize) -> String {
    match v {
        Value::String(s) => plain_text(s, max),
        Value::Null => String::new(),
        Value::Bool(false) => String::new(),
        other => plain_text(&other.to_string(), max),
    }
}

/// Arabic letters and no Latin ones: a quoted ayah or Arabic phrase.
pub fn is_arabic_line(t: &str) -> bool {
    t.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
        && !t.chars().any(|c| c.is_ascii_alphabetic())
}

/// One paragraph of commentary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub heading: bool,
    /// A quoted ayah, drawn right to left in the Quran font.
    pub arabic: bool,
    pub text: String,
}

/// HTML commentary to paragraphs.
pub fn html_blocks(html: &str) -> Vec<Block> {
    let s = drop_hidden(take_chars(html, MAX_TAFSIR * 2));
    let s = HEAD_RE.replace_all(&s, "\u{1}\u{2}");
    let s = BREAK_RE.replace_all(&s, "\u{1}");
    let s = TAG_RE.replace_all(&s, "");
    let decoded = decode_entities(&s);
    let mut out = Vec::new();
    let mut total = 0usize;
    for part in decoded.split('\u{1}') {
        if out.len() >= 300 || total >= MAX_TAFSIR {
            break;
        }
        let heading = part.contains('\u{2}');
        let text = take_chars(&squash(part), MAX_TAFSIR - total).to_string();
        if text.is_empty() {
            continue;
        }
        total += text.chars().count();
        out.push(Block {
            heading,
            arabic: !heading && is_arabic_line(&text),
            text,
        });
    }
    out
}

/// The first paragraphs, up to about `chars` characters, for the card
/// before "read more". Always at least one.
pub fn preview_blocks(blocks: &[Block], chars: usize) -> &[Block] {
    let mut n = 0;
    for (i, b) in blocks.iter().enumerate() {
        let len = b.text.chars().count();
        if i > 0 && n + len > chars {
            return &blocks[..i];
        }
        n += len;
    }
    blocks
}

/// One HTTP answer: the status code (`0` when there was none) and its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub code: u16,
    pub body: String,
}

/// Splits the plugin's curl output (body RS code RS, per URL) into parts.
/// Used for the test fixture, which is that output.
pub fn split_responses(raw: &str) -> Vec<Part> {
    let p: Vec<&str> = raw.split('\u{1e}').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < p.len() {
        out.push(Part {
            code: p[i + 1].parse().unwrap_or(0),
            body: p[i].to_string(),
        });
        i += 2;
    }
    out
}

fn parse_json(part: Option<&Part>) -> Option<Value> {
    let part = part?;
    if part.code != 200 {
        return None;
    }
    serde_json::from_str(&part.body).ok()
}

fn small_int(v: &Value, max: i64) -> u16 {
    match v.as_i64() {
        Some(n) if (1..=max).contains(&n) => n as u16,
        _ => 0,
    }
}

static KEY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{1,3}):(\d{1,3})$").unwrap());

/// The ayah numbers a tafsir passage covers in this surah, as (from, to).
pub fn covered_ayat(verses: &Value, surah: u16, ayah: u16) -> (u16, u16) {
    let mut nums: Vec<u16> = Vec::new();
    if let Some(obj) = verses.as_object() {
        for k in obj.keys().take(usize::from(MAX_AYAT)) {
            if let Some(c) = KEY_RE.captures(k)
                && c[1].parse::<u16>().ok() == Some(surah)
                && let Ok(a) = c[2].parse::<u16>()
            {
                nums.push(a);
            }
        }
    }
    if !nums.contains(&ayah) {
        nums.push(ayah);
    }
    nums.sort_unstable();
    (nums[0], nums[nums.len() - 1])
}

/// One word of the ayah: Uthmani text, English meaning, transliteration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub ar: String,
    pub en: String,
    pub tr: String,
}

/// Everything the tafseer card shows for one ayah. Any part may be empty if
/// its request failed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tafsir {
    pub surah: u16,
    pub ayah: u16,
    pub words: Vec<Word>,
    pub translation: String,
    pub juz: u16,
    pub page: u16,
    pub hizb: u16,
    pub sajda: bool,
    pub muyassar: String,
    pub kathir: Vec<Block>,
    pub kathir_from: u16,
    pub kathir_to: u16,
    /// All Arabic prose, so no block is marked as a quote.
    pub kathir_ar: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TafsirError {
    /// Nothing came back at all.
    Network,
    /// Answers came back but none was for this ayah and resource.
    Data,
}

/// The tafsir text of an answer, if it is the resource asked for and covers this ayah.
fn tafsir_text<'a>(
    doc: &'a Option<Value>,
    resource: i64,
    key: &str,
) -> Option<(&'a str, &'a Value)> {
    let t = &doc.as_ref()?["tafsir"];
    let text = t["text"].as_str()?;
    if t["resource_id"].as_i64() != Some(resource) {
        return None;
    }
    let verses = &t["verses"];
    if crate::model::truthy(verses) && !crate::model::truthy(&verses[key]) {
        return None;
    }
    Some((text, verses))
}

/// Parses the four answers for [`tafsir_urls`]`(surah, ayah)`, in order.
pub fn parse_tafsir(parts: &[Part], surah: u16, ayah: u16) -> Result<Tafsir, TafsirError> {
    if parts.len() != 4 {
        return Err(TafsirError::Network);
    }
    let key = format!("{surah}:{ayah}");
    let mut out = Tafsir {
        surah,
        ayah,
        kathir_from: ayah,
        kathir_to: ayah,
        ..Default::default()
    };
    let mut any = false;

    if let Some(doc) = parse_json(parts.first()) {
        let v = &doc["verse"];
        if v["verse_key"].as_str() == Some(key.as_str()) {
            if let Some(words) = v["words"].as_array() {
                for w in words.iter().take(MAX_WORDS + 50) {
                    if out.words.len() >= MAX_WORDS {
                        break;
                    }
                    if w["char_type_name"].as_str() != Some("word") {
                        continue;
                    }
                    let src = if crate::model::truthy(&w["text_uthmani"]) {
                        &w["text_uthmani"]
                    } else {
                        &w["text"]
                    };
                    let ar = plain_value(src, 80);
                    if ar.is_empty() {
                        continue;
                    }
                    out.words.push(Word {
                        ar,
                        en: plain_value(&w["translation"]["text"], 120),
                        tr: plain_value(&w["transliteration"]["text"], 80),
                    });
                }
            }
            if let Some(t) = v["translations"]
                .as_array()
                .and_then(|t| t.first())
                .filter(|t| crate::model::truthy(t))
            {
                out.translation = plain_value(&t["text"], 4000);
            }
            out.juz = small_int(&v["juz_number"], 30);
            out.page = small_int(&v["page_number"], 604);
            out.hizb = small_int(&v["hizb_number"], 60);
            out.sajda = !v["sajdah_number"].is_null();
            any = !out.words.is_empty() || !out.translation.is_empty();
        }
    }

    let mu = parse_json(parts.get(1));
    if let Some((text, _)) = tafsir_text(&mu, TAFSIR_MUYASSAR, &key) {
        out.muyassar = plain_text(text, 8000);
        any |= !out.muyassar.is_empty();
    }

    let ik = parse_json(parts.get(2));
    if let Some((text, verses)) = tafsir_text(&ik, TAFSIR_KATHIR, &key) {
        out.kathir = html_blocks(text);
        (out.kathir_from, out.kathir_to) = covered_ayat(verses, surah, ayah);
        any |= !out.kathir.is_empty();
    }

    let ka = parse_json(parts.get(3));
    if let Some((text, _)) = tafsir_text(&ka, TAFSIR_KATHIR_AR, &key) {
        out.kathir_ar = html_blocks(text)
            .into_iter()
            .map(|b| Block { arabic: false, ..b })
            .collect();
        any |= !out.kathir_ar.is_empty();
    }

    if any {
        Ok(out)
    } else if parts.iter().all(|p| p.code == 0) {
        Err(TafsirError::Network)
    } else {
        Err(TafsirError::Data)
    }
}
