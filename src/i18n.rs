//! English and Arabic strings (the plugin's `i18n/*.json`), with plurals and
//! Arabic-Indic digits for the Arabic interface.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;

use crate::model::arabic_digits;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, Default,
)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Ar,
}

impl Lang {
    pub fn rtl(self) -> bool {
        self == Lang::Ar
    }

    /// The language of the system locale: Arabic for any `ar*` locale.
    pub fn from_system() -> Lang {
        match sys_locale::get_locale() {
            Some(l) if l.to_lowercase().starts_with("ar") => Lang::Ar,
            _ => Lang::En,
        }
    }
}

enum Entry {
    Text(String),
    Plural(HashMap<String, String>),
}

type Table = HashMap<String, Entry>;

fn load(src: &str) -> Table {
    let v: Value = serde_json::from_str(src).expect("embedded i18n file is valid JSON");
    let mut t = Table::new();
    for (k, v) in v.as_object().expect("i18n file is an object") {
        let e = match v {
            Value::String(s) => Entry::Text(s.clone()),
            Value::Object(m) => Entry::Plural(
                m.iter()
                    .filter_map(|(f, s)| Some((f.clone(), s.as_str()?.to_string())))
                    .collect(),
            ),
            _ => continue,
        };
        t.insert(k.clone(), e);
    }
    t
}

static EN: LazyLock<Table> = LazyLock::new(|| load(include_str!("../i18n/en.json")));
static AR: LazyLock<Table> = LazyLock::new(|| load(include_str!("../i18n/ar.json")));

fn table(lang: Lang) -> &'static Table {
    match lang {
        Lang::En => &EN,
        Lang::Ar => &AR,
    }
}

/// CLDR plural category.
pub fn plural_form(lang: Lang, n: u64) -> &'static str {
    match lang {
        Lang::En => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
        Lang::Ar => match (n, n % 100) {
            (0, _) => "zero",
            (1, _) => "one",
            (2, _) => "two",
            (_, 3..=10) => "few",
            (_, 11..=99) => "many",
            _ => "other",
        },
    }
}

/// Numbers in the interface's digits.
pub fn num(lang: Lang, n: impl ToString) -> String {
    match lang {
        Lang::En => n.to_string(),
        Lang::Ar => arabic_digits(n),
    }
}

fn fill(s: &str, args: &[&str]) -> String {
    // %1..%9, highest first so %1 doesn't eat the start of %10 (there are none, but still).
    let mut out = s.to_string();
    for (i, a) in args.iter().enumerate().rev() {
        out = out.replace(&format!("%{}", i + 1), a);
    }
    out
}

/// The string `key`, falling back to English and then to the key itself.
pub fn t(lang: Lang, key: &str) -> String {
    ta(lang, key, &[])
}

/// The string `key` with `%1`, `%2`… filled in.
pub fn ta(lang: Lang, key: &str, args: &[&str]) -> String {
    let e = table(lang).get(key).or_else(|| EN.get(key));
    match e {
        Some(Entry::Text(s)) if !s.is_empty() || lang == Lang::Ar => fill(s, args),
        Some(Entry::Text(_)) | None => key.to_string(),
        Some(Entry::Plural(m)) => fill(m.get("other").map_or(key, |s| s), args),
    }
}

/// A counted string: picks the plural form for `n`, puts `n` (in the
/// interface's digits) in `%1` and `args` from `%2` on.
pub fn tn(lang: Lang, key: &str, n: u64, args: &[&str]) -> String {
    let n_s = num(lang, n);
    let mut all = vec![n_s.as_str()];
    all.extend_from_slice(args);
    let e = table(lang).get(key).or_else(|| EN.get(key));
    match e {
        Some(Entry::Plural(m)) => {
            let s = m
                .get(plural_form(lang, n))
                .or_else(|| m.get("other"))
                .map_or(key, |s| s);
            fill(s, &all)
        }
        Some(Entry::Text(s)) => fill(s, &all),
        None => key.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plurals() {
        assert_eq!(tn(Lang::En, "pages", 1, &[]), "1 page");
        assert_eq!(tn(Lang::En, "pages", 5, &[]), "5 pages");
        assert_eq!(tn(Lang::Ar, "pages", 1, &[]), "صفحة واحدة");
        assert_eq!(tn(Lang::Ar, "pages", 2, &[]), "صفحتان");
        assert_eq!(tn(Lang::Ar, "pages", 5, &[]), "٥ صفحات");
        assert_eq!(plural_form(Lang::Ar, 11), "many");
        assert_eq!(plural_form(Lang::Ar, 103), "few");
        assert_eq!(plural_form(Lang::Ar, 100), "other");
    }

    #[test]
    fn args_and_fallbacks() {
        assert_eq!(
            ta(Lang::En, "status.position", &["3", "7", "Alafasy"]),
            "Ayah 3 of 7 · Alafasy"
        );
        assert_eq!(t(Lang::En, "no.such.key"), "no.such.key");
        // The Arabic card leaves the separate Arabic sources line empty on purpose.
        assert_eq!(t(Lang::Ar, "tafsir.sourcesAr"), "");
    }

    #[test]
    fn both_languages_have_the_same_keys() {
        let mut en: Vec<_> = EN.keys().collect();
        let mut ar: Vec<_> = AR.keys().collect();
        en.sort();
        ar.sort();
        assert_eq!(en, ar);
    }
}
