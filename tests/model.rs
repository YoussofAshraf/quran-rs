//! The tests of Quran for Omarchy (tests/model.test.js), ported one for one,
//! against the same fixtures.

use chrono::NaiveDate;
use quran::data::{PAGE_START, SURAHS};
use quran::model::*;
use quran::tafsir::*;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("fixtures/fixture-112-husary.json");
const TAFSIR_FIXTURE: &str = include_str!("fixtures/fixture-tafsir-112-1.txt");

fn at(y: i32, m: u32, d: u32, h: u32, mi: u32) -> chrono::NaiveDateTime {
    NaiveDate::from_ymd_opt(y, m, d)
        .unwrap()
        .and_hms_opt(h, mi, 0)
        .unwrap()
}

#[test]
fn surahs_114_and_6236_ayat() {
    assert_eq!(SURAHS.len(), 114);
    assert_eq!(SURAHS.iter().map(|s| u32::from(s.ayat)).sum::<u32>(), 6236);
    for (i, s) in SURAHS.iter().enumerate() {
        assert_eq!(usize::from(s.number), i + 1);
    }
}

#[test]
fn reciters_are_unique_well_formed_ids() {
    let re = regex::Regex::new(r"^ar\.[a-z]+$").unwrap();
    let mut ids: Vec<&str> = RECITERS.iter().map(|r| r.id).collect();
    assert!(ids.iter().all(|id| re.is_match(id)));
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), RECITERS.len());
    assert!(is_reciter(DEFAULT_RECITER));
}

#[test]
fn urls_only_from_valid_surah_and_listed_reciter() {
    assert_eq!(
        surah_url(2, "ar.alafasy").as_deref(),
        Some("https://api.alquran.cloud/v1/surah/2/ar.alafasy")
    );
    assert_eq!(surah_url(0, "ar.alafasy"), None);
    assert_eq!(surah_url(115, "ar.alafasy"), None);
    assert_eq!(surah_url(2, "ar.alafasy/../../x"), None);
    assert_eq!(surah_url(2, "en.walk"), None);
    assert_eq!(clamp_surah(-3), 1);
    assert_eq!(clamp_surah(114), 114);
}

#[test]
fn audio_urls_must_be_on_the_cdn() {
    assert!(is_audio_url(
        "https://cdn.islamic.network/quran/audio/128/ar.alafasy/1.mp3"
    ));
    assert!(!is_audio_url("https://evil.example/quran/audio/1.mp3"));
    assert!(!is_audio_url(
        "http://cdn.islamic.network/quran/audio/128/ar.alafasy/1.mp3"
    ));
    assert!(!is_audio_url(
        "https://cdn.islamic.network/quran/audio/128/a b.mp3"
    ));
    assert!(!is_audio_url(
        "https://cdn.islamic.network/quran/audio/x?.mp3"
    ));
}

#[test]
fn basmala_lifted_except_fatiha_and_tawba() {
    let b = "بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ";
    assert_eq!(strip_basmala(&format!("{b} الٓمٓ"), 2), "الٓمٓ");
    assert_eq!(strip_basmala("بِّسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ قُلْ", 95), "قُلْ");
    assert_eq!(strip_basmala(b, 1), b);
    let t = "بَرَآءَةٌۭ مِّنَ ٱللَّهِ وَرَسُولِهِۦٓ إِلَى";
    assert_eq!(strip_basmala(t, 9), t);
    assert!(!shows_basmala(1) && !shows_basmala(9) && shows_basmala(2));
}

#[test]
fn parses_a_real_response() {
    let s = parse_surah(FIXTURE, 112, "ar.husary").unwrap();
    assert_eq!(s.ayat.len(), 4);
    assert_eq!(s.ayat[0].n, 1);
    assert!(s.ayat[0].text.starts_with("قُلْ"), "{}", s.ayat[0].text);
    assert!(s.ayat.iter().all(|a| is_audio_url(&a.audio)));
}

#[test]
fn rejects_wrong_surah_bad_shapes_and_bad_audio() {
    assert_eq!(
        parse_surah(FIXTURE, 113, "ar.husary"),
        Err(SurahError::Surah)
    );
    assert_eq!(
        parse_surah("not json", 112, "ar.husary"),
        Err(SurahError::Parse)
    );
    assert_eq!(
        parse_surah(r#"{"code":404}"#, 112, "ar.husary"),
        Err(SurahError::Shape)
    );
    let mut doc: Value = serde_json::from_str(FIXTURE).unwrap();
    doc["data"]["ayahs"][1]["audio"] = json!("https://evil.example/x.mp3");
    assert_eq!(
        parse_surah(&doc.to_string(), 112, "ar.husary"),
        Err(SurahError::Audio)
    );
    let mut doc2: Value = serde_json::from_str(FIXTURE).unwrap();
    doc2["data"]["ayahs"][2]["text"] = json!("x".repeat(5000));
    assert_eq!(
        parse_surah(&doc2.to_string(), 112, "ar.husary"),
        Err(SurahError::Ayah)
    );
}

#[test]
fn markup_shaped_text_stays_text_and_control_chars_removed() {
    let mut doc: Value = serde_json::from_str(FIXTURE).unwrap();
    doc["data"]["ayahs"][1]["text"] = json!("<img src=\"https://example.invalid/t\">\u{7}");
    let s = parse_surah(&doc.to_string(), 112, "ar.husary").unwrap();
    assert_eq!(s.ayat[1].text, "<img src=\"https://example.invalid/t\">");
}

#[test]
fn what_comes_after_an_ayah() {
    let p = |surah, ayah| Some(Pos { surah, ayah });
    assert_eq!(after(1, 3, 7, Repeat::Off, true), p(1, 4));
    assert_eq!(after(1, 7, 7, Repeat::Off, true), p(2, 1));
    assert_eq!(after(114, 6, 6, Repeat::Off, true), p(1, 1));
    assert_eq!(after(1, 7, 7, Repeat::Off, false), None);
    assert_eq!(after(1, 7, 7, Repeat::Surah, true), p(1, 1));
    assert_eq!(after(1, 5, 7, Repeat::Ayah, true), p(1, 5));
    assert_eq!(Repeat::Ayah.next(), Repeat::Off);
}

#[test]
fn saved_state_validated_and_v1_carries_over() {
    assert_eq!(adopt_state(&Value::Null), State::default());
    let s = adopt_state(
        &json!({ "surah": 36, "ayah": 12, "reciter": "ar.husary", "repeat": "ayah", "fontScale": 1.3, "target": 10 }),
    );
    assert_eq!(s.surah, 36);
    assert_eq!(s.repeat, Repeat::Ayah);
    assert_eq!(s.target, 10);
    let bad = adopt_state(
        &json!({ "surah": 999, "ayah": -1, "reciter": "$(rm -rf ~)", "repeat": "x", "fontScale": 50, "target": 1e9,
        "reading": { "day": "../x", "pages": [1] }, "history": { "x": 3, "2026-01-01": "y" },
        "reminders": { "times": ["25:00", "nope", "07:05", "7:05"], "days": [1, 2], "message": "a\u{0}b".repeat(200) } }),
    );
    let d = State::default();
    assert_eq!(bad.surah, 1);
    assert_eq!(bad.reciter, d.reciter);
    assert_eq!(bad.target, d.target);
    assert!(bad.history.is_empty());
    assert_eq!(bad.reading, d.reading);
    assert_eq!(bad.reminders.times, vec!["07:05"]);
    assert_eq!(bad.reminders.days, d.reminders.days);
    assert!(bad.reminders.message.chars().count() <= 200 && !bad.reminders.message.contains('\0'));
    assert!(adopt_state(&json!({ "repeat": "continue" })).auto_next);
    assert!(!adopt_state(&json!({ "repeat": "stop" })).auto_next);
    assert_eq!(
        adopt_state(&json!({ "repeat": "stop" })).repeat,
        Repeat::Off
    );
}

#[test]
fn state_round_trips_through_json() {
    let mut s = State {
        surah: 18,
        ..Default::default()
    };
    s.history.insert("2026-12-20".into(), 4);
    s.reading = Reading {
        day: "2026-12-20".into(),
        pages: vec![293, 294],
        last_page: 294,
    };
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(adopt_state(&v), s);
}

#[test]
fn sleep_timer_steps_and_fade() {
    assert_eq!(next_sleep(Sleep::Off), Sleep::Minutes(15));
    assert_eq!(next_sleep(Sleep::Minutes(90)), Sleep::SurahEnd);
    assert_eq!(next_sleep(Sleep::SurahEnd), Sleep::Off);
    assert_eq!(sleep_fade(60_000), 1.0);
    assert_eq!(sleep_fade(10_000), 0.5);
    assert_eq!(sleep_fade(-5), 0.0);
    assert_eq!(format_countdown(61_000), "1:01");
}

#[test]
fn pages_of_the_mushaf() {
    assert_eq!(PAGE_START.len(), 604);
    assert_eq!(page_of(1, 1), 1);
    assert_eq!(page_of(1, 7), 1);
    assert_eq!(page_of(2, 1), 2);
    assert_eq!(page_of(2, 255), 42);
    assert_eq!(page_of(18, 1), 293);
    assert_eq!(page_of(114, 6), 604);
    assert!(ends_page(1, 7, 7));
    assert!(!ends_page(1, 6, 7));
    assert!(ends_page(114, 6, 6));
    assert!(!ends_page(112, 4, 4)); // 112–114 share page 604
}

#[test]
fn todays_target_history_and_streak() {
    let r0 = Reading {
        day: "2026-12-15".into(),
        pages: vec![1, 2, 3],
        last_page: 3,
    };
    let mut r = record_page(&r0, &History::new(), "2026-12-16", 4, 2);
    assert_eq!(
        r.reading,
        Reading {
            day: "2026-12-16".into(),
            pages: vec![4],
            last_page: 4
        }
    );
    assert!(r.fresh && !r.reached_target);
    r = record_page(&r.reading, &r.history, "2026-12-16", 5, 2);
    assert!(r.reached_target);
    r = record_page(&r.reading, &r.history, "2026-12-16", 5, 2);
    assert!(!r.fresh && !r.reached_target);
    let mut h: History = [
        ("2026-12-13", 5),
        ("2026-12-14", 5),
        ("2026-12-15", 6),
        ("2026-12-16", 1),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    assert_eq!(streak(&h, "2026-12-16", 5), 3);
    h.insert("2026-12-16".into(), 5);
    assert_eq!(streak(&h, "2026-12-16", 5), 4);
    assert_eq!(streak(&History::new(), "2026-12-16", 5), 0);
    let leap: History = [("2026-02-28".to_string(), 5), ("2026-03-01".to_string(), 5)].into();
    assert_eq!(streak(&leap, "2026-03-01", 5), 2);
    let rd = |last_page| Reading {
        last_page,
        ..Default::default()
    };
    assert_eq!(next_page(Some(&rd(604))), 1);
    assert_eq!(next_page(Some(&rd(41))), 42);
    assert_eq!(next_page(None), 1);
    assert_eq!(
        day_key(NaiveDate::from_ymd_opt(2026, 1, 5).unwrap()),
        "2026-01-05"
    );
}

#[test]
fn history_keeps_sixty_days() {
    let mut h = History::new();
    let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    for i in 0..100 {
        h.insert(day_key(start + chrono::Duration::days(i)), 1);
    }
    let r = record_page(&Reading::default(), &h, "2026-06-01", 7, 5);
    assert_eq!(r.history.len(), 60);
    assert_eq!(r.history["2026-06-01"], 1);
}

#[test]
fn reminder_times() {
    assert_eq!(parse_time("05:30"), Some(330));
    assert_eq!(parse_time("24:00"), None);
    assert_eq!(
        normalize_times(&["21:00", "5:30", "21:00", "x"]),
        vec!["05:30", "21:00"]
    );
    let all = [true; 7];
    let now = at(2026, 12, 16, 6, 0); // a Wednesday
    assert_eq!(
        next_reminder(now, &["05:30", "21:00"], &all),
        Some(at(2026, 12, 16, 21, 0))
    );
    assert_eq!(
        next_reminder(at(2026, 12, 16, 22, 0), &["05:30"], &all),
        Some(at(2026, 12, 17, 5, 30))
    );
    let fridays = [false, false, false, false, false, true, false];
    assert_eq!(
        next_reminder(now, &["09:00"], &fridays),
        Some(at(2026, 12, 18, 9, 0))
    );
    assert_eq!(next_reminder::<&str>(now, &[], &all), None);
    assert_eq!(next_reminder(now, &["09:00"], &[false; 7]), None);
    assert_eq!(clean_message("hi\nthere"), "hi there");
}

#[test]
fn digits_and_names() {
    assert_eq!(arabic_digits(255), "٢٥٥");
    assert_eq!(strip_marks("سُورَةُ ٱلْفَاتِحَةِ"), "سورة الفاتحة");
    assert_eq!(plain_arabic_name(1), "الفاتحة");
    assert!(surah_matches(2, "baqara"));
    assert!(surah_matches(2, "البقرة"));
    assert!(surah_matches(36, "36"));
    assert!(!surah_matches(1, "baqara"));
}

#[test]
fn tafseer_urls_only_from_a_real_ayah() {
    let u = tafsir_urls(2, 255, 286);
    assert_eq!(u.len(), 4);
    assert_eq!(
        u[0],
        "https://api.quran.com/api/v4/verses/by_key/2:255?words=true&word_fields=text_uthmani&translations=20"
    );
    assert_eq!(
        u[1],
        "https://api.quran.com/api/v4/tafsirs/16/by_ayah/2:255"
    );
    assert_eq!(
        u[2],
        "https://api.quran.com/api/v4/tafsirs/169/by_ayah/2:255"
    );
    assert_eq!(
        u[3],
        "https://api.quran.com/api/v4/tafsirs/14/by_ayah/2:255"
    );
    assert!(tafsir_urls(2, 287, 286).is_empty());
    assert!(tafsir_urls(2, 0, 286).is_empty());
    assert!(tafsir_urls(115, 1, 5).is_empty());
    assert!(tafsir_urls(2, 1, 999).is_empty());
}

#[test]
fn parses_a_real_tafseer_response_112_1() {
    let r = parse_tafsir(&split_responses(TAFSIR_FIXTURE), 112, 1).unwrap();
    assert_eq!(r.words.len(), 4);
    assert_eq!(r.words[0].ar, "قُلْ");
    assert_eq!(r.words[3].ar, "أَحَدٌ");
    assert_eq!(r.words[2].en, "(is) Allah");
    assert_eq!(r.words[0].en, "Say");
    assert_eq!(r.words[0].tr, "qul");
    assert!(
        r.translation.starts_with("Say, \"He is All"),
        "{}",
        r.translation
    );
    assert!(!r.translation.contains('<') && !r.translation.contains("foot_note"));
    assert!(r.muyassar.starts_with("قل"), "{}", r.muyassar);
    assert_eq!((r.juz, r.page, r.sajda), (30, 604, false));
    assert!(r.kathir.len() > 5);
    assert!(r.kathir[0].heading);
    assert!(r.kathir.iter().any(|b| b.arabic));
    let tag = regex::Regex::new(r"</?(p|h2)").unwrap();
    assert!(r.kathir.iter().all(|b| !tag.is_match(&b.text)));
    assert_eq!((r.kathir_from, r.kathir_to), (1, 4));
    assert!(r.kathir_ar.len() > 10);
    assert!(
        r.kathir_ar
            .iter()
            .all(|b| !b.arabic && !b.text.contains(['<', '>']))
    );
    assert!(
        r.kathir_ar[0]
            .text
            .chars()
            .any(|c| ('\u{600}'..='\u{6ff}').contains(&c))
    );
    assert!(
        !r.kathir_ar
            .iter()
            .any(|b| b.text.chars().any(|c| c.is_ascii_alphabetic()))
    );
}

#[test]
fn tafseer_for_another_ayah_or_broken_is_not_shown() {
    let parts = split_responses(TAFSIR_FIXTURE);
    let sp = |s: &str| split_responses(s);
    assert!(parse_tafsir(&parts, 113, 1).is_err());
    assert_eq!(
        parse_tafsir(&sp("garbage"), 112, 1),
        Err(TafsirError::Network)
    );
    assert_eq!(
        parse_tafsir(
            &sp("\u{1e}000\u{1e}\u{1e}000\u{1e}\u{1e}000\u{1e}\u{1e}000\u{1e}"),
            112,
            1
        ),
        Err(TafsirError::Network)
    );
    assert_eq!(
        parse_tafsir(
            &sp("x\u{1e}500\u{1e}y\u{1e}404\u{1e}{\u{1e}200\u{1e}z\u{1e}200\u{1e}"),
            112,
            1
        ),
        Err(TafsirError::Data)
    );
    // One part failing leaves the others.
    let mut partial = parts.clone();
    partial[1] = Part {
        code: 503,
        body: "oops".into(),
    };
    partial[3] = Part {
        code: 200,
        body: "{}".into(),
    };
    let r = parse_tafsir(&partial, 112, 1).unwrap();
    assert!(
        r.muyassar.is_empty()
            && r.words.len() == 4
            && !r.kathir.is_empty()
            && r.kathir_ar.is_empty()
    );
    // Only three responses means the run was cut short.
    assert_eq!(parse_tafsir(&parts[..3], 112, 1), Err(TafsirError::Network));
    // A tafseer from another work is not passed off as the Arabic Ibn Kathir.
    let mut wrong = parts.clone();
    wrong[3].body = wrong[3]
        .body
        .replace("\"resource_id\":14", "\"resource_id\":15");
    assert!(parse_tafsir(&wrong, 112, 1).unwrap().kathir_ar.is_empty());
}

#[test]
fn tafseer_html_becomes_plain_text() {
    assert_eq!(
        plain_text(
            "a<span class=\"blue\"> b</span> &amp; c<sup foot_note=1>1</sup>",
            MAX_TAFSIR
        ),
        "a b & c"
    );
    assert_eq!(plain_text("&lt;img src=x&gt;", MAX_TAFSIR), "<img src=x>");
    assert_eq!(
        plain_text("<img src=\"https://example.invalid/t\">hi", MAX_TAFSIR),
        "hi"
    );
    assert_eq!(plain_text("x&#0;y&#x7;z&#1600;", MAX_TAFSIR), "x y zـ");
    assert_eq!(plain_text("a\u{0}\nb", MAX_TAFSIR), "a b");
    assert_eq!(plain_text("", MAX_TAFSIR), "");
    assert_eq!(plain_text(&"x".repeat(10), 4), "xxxx");
    let b = html_blocks(
        "<h2>Title</h2><p>Allah said,</p><p>قُلْ هُوَ ٱللَّهُ</p><p></p><p>(Say) <b>more</b></p><script>x</script>",
    );
    let blk = |heading, arabic, text: &str| Block {
        heading,
        arabic,
        text: text.into(),
    };
    assert_eq!(
        b,
        vec![
            blk(true, false, "Title"),
            blk(false, false, "Allah said,"),
            blk(false, true, "قُلْ هُوَ ٱللَّهُ"),
            blk(false, false, "(Say) more"),
        ]
    );
    assert!(
        html_blocks(&format!("<p>{}</p>", "x".repeat(100_000)))[0]
            .text
            .len()
            <= 60_000
    );
    let blocks: Vec<Block> = ["a", "b", "c"]
        .iter()
        .map(|c| blk(false, false, &c.repeat(400)))
        .collect();
    assert_eq!(preview_blocks(&blocks, 900).len(), 2);
    assert_eq!(
        preview_blocks(&[blk(false, false, &"z".repeat(5000))], 900).len(),
        1
    );
    assert_eq!(
        covered_ayat(
            &json!({ "112:1": {}, "112:3": {}, "113:1": {}, "x": {} }),
            112,
            2
        ),
        (1, 3)
    );
    assert_eq!(covered_ayat(&Value::Null, 5, 7), (7, 7));
}

#[test]
fn tafseer_on_hover_setting_saved_and_validated() {
    assert!(State::default().tafsir_hover);
    assert!(!adopt_state(&json!({ "tafsirHover": false })).tafsir_hover);
    assert!(adopt_state(&json!({ "tafsirHover": "no" })).tafsir_hover);
}
