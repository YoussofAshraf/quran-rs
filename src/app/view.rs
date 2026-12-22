//! The reader window and the mini player.

use iced::widget::{
    Column, Row, button, center, column, combo_box, container, mouse_area, opaque, pick_list,
    progress_bar, row, scrollable, sensor, space, stack, svg, text, text_input, tooltip,
};
use iced::{
    Alignment, Background, Border, Color, Element, Font, Length, Padding, Theme, alignment, border,
    mouse,
};

use quran::data;
use quran::model::{self, Repeat, Sleep};
use quran::storage::QuranFont;

use super::icons::{self, Icon};
use super::theme::{Palette, mix};
use super::{AYAT_ID, App, Message, Play, WIDE, card, settings};

pub const ROW_SPACING: f32 = 6.0;
pub const LIST_PADDING: f32 = 10.0;
/// Rows report their size however far they are from the viewport, so the
/// scroll position of any ayah is known exactly, not estimated.
const MEASURE_ALL: f32 = 1.0e7;
/// Wide enough to dock the tafseer beside the ayat instead of over them.
const DOCK: f32 = 1240.0;
const SIDE_W: f32 = 270.0;
pub const CARD_W: f32 = 430.0;

pub const AMIRI: Font = Font::with_name("Amiri Quran");
pub const NASKH: Font = Font::with_name("Noto Naskh Arabic");

/// The tafseer card sits beside the ayat, not over them.
pub fn docked(app: &App) -> bool {
    app.width >= DOCK && app.card.is_some() && !app.settings_open
}

pub fn quran_font(app: &App) -> Font {
    match app.config.quran_font {
        QuranFont::Amiri => AMIRI,
        QuranFont::Naskh => NASKH,
    }
}

pub fn quran_size(app: &App) -> f32 {
    (28.0 * app.state.font_scale).round()
}

// ---------- Small building blocks ----------

pub fn icon<'a>(i: Icon, color: Color, size: f32) -> Element<'a, Message> {
    svg(icons::handle(i))
        .width(size)
        .height(size)
        .style(move |_: &Theme, _| svg::Style { color: Some(color) })
        .into()
}

pub fn flat(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered => Some(Background::Color(p.soft(p.fg, 0.08))),
            button::Status::Pressed => Some(Background::Color(p.soft(p.fg, 0.14))),
            _ => None,
        };
        button::Style {
            background: bg,
            text_color: if status == button::Status::Disabled {
                p.soft(p.fg, 0.35)
            } else {
                p.fg
            },
            border: border::rounded(6),
            ..button::Style::default()
        }
    }
}

pub fn outlined(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let base = if active {
            p.soft(p.accent, 0.16)
        } else {
            Color::TRANSPARENT
        };
        let bg = match status {
            button::Status::Hovered => mix_a(base, p.soft(p.fg, 0.06)),
            button::Status::Pressed => mix_a(base, p.soft(p.fg, 0.12)),
            _ => base,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { p.accent } else { p.fg },
            border: Border {
                color: if active {
                    p.soft(p.accent, 0.6)
                } else {
                    p.line()
                },
                width: 1.0,
                radius: 6.0.into(),
            },
            ..button::Style::default()
        }
    }
}

fn mix_a(a: Color, b: Color) -> Color {
    if a.a == 0.0 {
        b
    } else {
        Color {
            a: (a.a + b.a).min(1.0),
            ..a
        }
    }
}

pub fn panel(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface)),
        border: Border {
            color: p.line(),
            width: 1.0,
            radius: 8.0.into(),
        },
        text_color: Some(p.fg),
        ..container::Style::default()
    }
}

fn tip_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface)),
        border: Border {
            color: p.line(),
            width: 1.0,
            radius: 6.0.into(),
        },
        text_color: Some(p.fg),
        ..container::Style::default()
    }
}

pub fn icon_button<'a>(
    app: &App,
    i: Icon,
    color: Color,
    size: f32,
    msg: Option<Message>,
    tip: String,
) -> Element<'a, Message> {
    let p = app.palette;
    let b = button(icon(i, color, size))
        .padding(7)
        .style(flat(p))
        .on_press_maybe(msg);
    tooltip(
        b,
        container(text(tip).size(12))
            .padding([4, 8])
            .style(tip_style(p)),
        tooltip::Position::Top,
    )
    .gap(4)
    .into()
}

pub fn dim<'a>(app: &App, s: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(s).size(12.5).color(app.palette.muted)
}

/// Lays children out in reading order: right to left in the Arabic interface.
pub fn line<'a>(app: &App, mut items: Vec<Element<'a, Message>>) -> Row<'a, Message> {
    if app.lang.rtl() {
        items.reverse();
    }
    Row::with_children(items)
        .spacing(8)
        .align_y(Alignment::Center)
}

pub fn ui_align(app: &App) -> alignment::Horizontal {
    if app.lang.rtl() {
        alignment::Horizontal::Right
    } else {
        alignment::Horizontal::Left
    }
}

pub fn ui_text<'a>(app: &App, s: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(s).width(Length::Fill).align_x(ui_align(app))
}

fn thin_bar<'a>(p: Palette, value: f32) -> Element<'a, Message> {
    progress_bar(0.0..=1.0, value)
        .girth(4)
        .style(move |_: &Theme| progress_bar::Style {
            background: Background::Color(p.soft(p.fg, 0.1)),
            bar: Background::Color(p.accent),
            border: border::rounded(2),
        })
        .into()
}

// ---------- The reader window ----------

pub fn main(app: &App) -> Element<'_, Message> {
    let p = app.palette;
    let wide = app.width >= WIDE;
    let docked = docked(app);

    let content: Element<Message> = if app.settings_open {
        settings::view(app)
    } else {
        ayat(app)
    };
    let content: Element<Message> = match (app.card, docked, app.settings_open) {
        (Some(c), false, false) => stack![
            content,
            container(opaque(card::view(app, c)))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(8)
                .align_x(if app.lang.rtl() {
                    alignment::Horizontal::Left
                } else {
                    alignment::Horizontal::Right
                })
        ]
        .into(),
        _ => content,
    };

    let mut center_col = column![header(app)].spacing(10);
    if !wide {
        center_col = center_col.push(target_strip(app));
    }
    center_col = center_col.push(content).push(transport(app));

    let mut body: Vec<Element<Message>> = Vec::new();
    if wide {
        body.push(sidebar(app));
    }
    body.push(center_col.width(Length::Fill).into());
    if docked && let Some(c) = app.card {
        body.push(card::view(app, c));
    }
    let body = line(app, body)
        .spacing(14)
        .align_y(Alignment::Start)
        .height(Length::Fill);

    container(body)
        .padding(14)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(p.bg)),
            text_color: Some(p.fg),
            ..container::Style::default()
        })
        .into()
}

fn header(app: &App) -> Element<'_, Message> {
    let p = app.palette;
    let s = data::surah(app.state.surah);
    let title = column![
        ui_text(app, app.surah_name(s.number)).size(20),
        ui_text(
            app,
            app.ta(
                "surah.subtitle",
                &[
                    if app.arabic() { s.name } else { s.meaning },
                    &app.tn("surah.ayat", u64::from(s.ayat), &[]),
                    &app.t(if s.meccan {
                        "surah.meccan"
                    } else {
                        "surah.medinan"
                    }),
                ],
            ),
        )
        .size(12.5)
        .color(p.muted),
    ]
    .spacing(2)
    .width(Length::Fill);

    let tools = line(
        app,
        vec![
            icon_button(
                app,
                Icon::Minus,
                p.fg,
                16.0,
                Some(Message::Font(-1)),
                app.t("font.smaller"),
            ),
            icon_button(
                app,
                Icon::Plus,
                p.fg,
                16.0,
                Some(Message::Font(1)),
                app.t("font.larger"),
            ),
            icon_button(
                app,
                Icon::Book,
                if app.card.is_some() { p.accent } else { p.fg },
                18.0,
                Some(Message::ToggleTafsir),
                format!("{} (T)", app.t("tafsir.title")),
            ),
            icon_button(
                app,
                Icon::Mini,
                if app.mini.is_some() { p.accent } else { p.fg },
                18.0,
                Some(Message::ToggleMini),
                app.t("window.mini"),
            ),
            icon_button(
                app,
                if app.settings_open {
                    Icon::Close
                } else {
                    Icon::Gear
                },
                if app.settings_open { p.accent } else { p.fg },
                18.0,
                Some(Message::ToggleSettings),
                app.t(if app.settings_open {
                    "settings.close"
                } else {
                    "settings.open"
                }),
            ),
        ],
    )
    .spacing(0);

    let top = line(app, vec![title.into(), tools.into()]);

    let reciter = pick_list(
        app.reciter_options(),
        app.reciter_options()
            .into_iter()
            .find(|c| c.value == app.state.reciter),
        Message::PickReciter,
    )
    .width(Length::Fill)
    .text_size(14);

    let mut pickers: Vec<Element<Message>> = Vec::new();
    if app.width < WIDE {
        let selected = app.surah_option(app.state.surah);
        pickers.push(
            combo_box(
                &app.surah_box,
                &app.t("pick.surahSearch"),
                Some(&selected),
                Message::PickSurah,
            )
            .width(Length::Fill)
            .size(14)
            .into(),
        );
    }
    pickers.push(reciter.into());
    column![top, line(app, pickers)].spacing(10).into()
}

fn target_strip(app: &App) -> Element<'_, Message> {
    let p = app.palette;
    let done = app.pages_today();
    let target = app.state.target;
    let streak = app.streak();
    let mut items: Vec<Element<Message>> = vec![
        text(app.ta("target.short", &[&app.num(done), &app.num(target)]))
            .size(13)
            .into(),
        container(thin_bar(p, done as f32 / f32::from(target.max(1))))
            .width(Length::Fill)
            .into(),
    ];
    if streak > 0 {
        items.push(dim(app, app.tn("streak.days", u64::from(streak), &[])).into());
    }
    items.push(
        tooltip(
            button(text(app.ta("target.markShort", &[&app.num(app.current_page())])).size(12.5))
                .padding([4, 10])
                .style(outlined(p, false))
                .on_press(Message::MarkPage),
            container(text(app.t("target.markTip")).size(12))
                .padding([4, 8])
                .style(tip_style(p)),
            tooltip::Position::Bottom,
        )
        .into(),
    );
    container(line(app, items).spacing(10))
        .padding([8, 12])
        .style(panel(p))
        .into()
}

pub fn target_card(app: &App) -> Element<'_, Message> {
    let p = app.palette;
    let done = app.pages_today();
    let target = app.state.target;
    let streak = app.streak();
    let met = done >= usize::from(target);
    let mut col = column![
        ui_text(app, app.t("target.title"))
            .size(12.5)
            .color(p.muted),
        ui_text(
            app,
            format!(
                "{} / {}",
                app.num(done),
                app.tn("pages", u64::from(target), &[])
            )
        )
        .size(22),
        thin_bar(p, done as f32 / f32::from(target.max(1))),
        ui_text(
            app,
            if met {
                app.t("target.met")
            } else {
                app.ta(
                    "target.left",
                    &[&app.tn("pages", (usize::from(target) - done) as u64, &[])],
                )
            },
        )
        .size(12.5)
        .color(if met { p.green } else { p.muted }),
    ]
    .spacing(6);
    if streak > 0 {
        col = col.push(
            ui_text(app, app.tn("streak.days", u64::from(streak), &[]))
                .size(12.5)
                .color(p.yellow),
        );
    }
    let next = model::next_page(Some(&app.state.reading));
    col = col.push(tooltip(
        button(ui_text(app, app.ta("target.mark", &[&app.num(app.current_page())])).size(13))
            .width(Length::Fill)
            .padding([6, 10])
            .style(outlined(p, true))
            .on_press(Message::MarkPage),
        container(text(app.t("target.markTip")).size(12))
            .padding([4, 8])
            .style(tip_style(p)),
        tooltip::Position::Bottom,
    ));
    if next != app.current_page() {
        col = col.push(
            button(ui_text(app, app.ta("target.continue", &[&app.num(next)])).size(13))
                .width(Length::Fill)
                .padding([6, 10])
                .style(outlined(p, false))
                .on_press(Message::ContinueTarget),
        );
    }
    container(col).padding(12).style(panel(p)).into()
}

fn sidebar(app: &App) -> Element<'_, Message> {
    let p = app.palette;
    let mut col = column![target_card(app)].spacing(10);
    if let Some(at) = app.next_reminder {
        let when = format!("{} {}", day_name(app, at.date()), at.format("%H:%M"));
        col = col.push(
            ui_text(app, app.ta("reminder.next", &[&when]))
                .size(12.5)
                .color(p.muted),
        );
    }
    col = col.push(ui_text(app, app.t("pick.surah")).size(12.5).color(p.muted));
    col = col.push(
        text_input(&app.t("pick.surahSearch"), &app.surah_filter)
            .on_input(Message::SurahFilter)
            .size(14)
            .padding(8)
            .align_x(ui_align(app)),
    );
    let q = app.surah_filter.trim();
    let mut list = Column::new().spacing(2).padding(Padding {
        right: 10.0,
        ..Padding::ZERO
    });
    for n in 1..=model::SURAH_COUNT {
        if !q.is_empty() && !model::surah_matches(n, q) {
            continue;
        }
        let s = data::surah(n);
        let current = n == app.state.surah;
        let other = if app.arabic() {
            s.name.to_string()
        } else {
            model::plain_arabic_name(n)
        };
        let item = column![
            line(
                app,
                vec![
                    text(app.num(n))
                        .size(12)
                        .color(p.muted)
                        .width(28)
                        .align_x(alignment::Horizontal::Center)
                        .into(),
                    ui_text(app, app.surah_name(n)).size(14).into(),
                    text(other).size(13).color(p.muted).into(),
                ]
            ),
            ui_text(
                app,
                format!(
                    "{} · {}",
                    app.tn("surah.ayat", u64::from(s.ayat), &[]),
                    s.meaning
                )
            )
            .size(11.5)
            .color(p.muted),
        ]
        .spacing(1);
        list = list.push(
            button(item)
                .width(Length::Fill)
                .padding([5, 8])
                .style(move |t, st| {
                    let mut s = flat(p)(t, st);
                    if current {
                        s.background = Some(Background::Color(p.soft(p.accent, 0.16)));
                        s.text_color = p.fg;
                    }
                    s
                })
                .on_press(Message::OpenSurah(n)),
        );
    }
    col = col.push(scrollable(list).height(Length::Fill));
    container(col).width(SIDE_W).height(Length::Fill).into()
}

pub fn day_name(app: &App, d: chrono::NaiveDate) -> &'static str {
    use chrono::Datelike;
    day_names(app)[d.weekday().num_days_from_sunday() as usize]
}

pub fn day_names(app: &App) -> [&'static str; 7] {
    if app.arabic() {
        [
            "الأحد",
            "الإثنين",
            "الثلاثاء",
            "الأربعاء",
            "الخميس",
            "الجمعة",
            "السبت",
        ]
    } else {
        ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
    }
}

fn ayat(app: &App) -> Element<'_, Message> {
    let p = app.palette;
    let frame = move |_: &Theme| container::Style {
        background: Some(Background::Color(p.soft(p.fg, 0.025))),
        border: Border {
            color: p.soft(p.fg, 0.08),
            width: 1.0,
            radius: 8.0.into(),
        },
        ..container::Style::default()
    };

    let Some(text_data) = app.text() else {
        let inner: Element<Message> = match app.load_error {
            Some(e) => column![
                text(app.t(match e {
                    quran::net::LoadError::Network => "error.network",
                    quran::net::LoadError::Data => "error.data",
                }))
                .color(p.red),
                button(text(app.t("retry")))
                    .padding([6, 14])
                    .style(outlined(p, true))
                    .on_press(Message::Retry),
            ]
            .spacing(12)
            .align_x(Alignment::Center)
            .into(),
            None => dim(app, app.t("loading")).size(14).into(),
        };
        return container(center(inner))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(frame)
            .into();
    };

    let font = quran_font(app);
    let size = quran_size(app);
    let s = data::surah(text_data.surah);
    let mut head = column![
        text(s.arabic)
            .font(font)
            .size(size * 1.1)
            .color(p.fg)
            .shaping(text::Shaping::Advanced),
    ]
    .align_x(Alignment::Center)
    .spacing(4)
    .width(Length::Fill)
    .padding([8, 0]);
    if model::shows_basmala(s.number) {
        head = head.push(
            text("بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ")
                .font(font)
                .size(size * 1.1)
                .color(p.accent)
                .shaping(text::Shaping::Advanced)
                .line_height(1.7),
        );
    }
    let head = sensor(head)
        .on_show(Message::HeaderSize)
        .on_resize(Message::HeaderSize)
        .anticipate(MEASURE_ALL)
        .key(s.number);

    let mut list = Column::new()
        .spacing(ROW_SPACING)
        .padding(LIST_PADDING)
        .push(head);
    let badge = (size * 1.15).round();
    let started = app.started();
    for a in &text_data.ayat {
        let n = a.n;
        let current = n == app.state.ayah;
        let live = current && started;
        let hovered = app.hovered == Some(n);
        let fg = if started && !current {
            p.soft(p.fg, 0.5)
        } else {
            p.fg
        };
        let mut body = a.text.clone();
        if a.sajda {
            body.push_str(" ۩");
        }
        let words = text(body)
            .font(font)
            .size(size)
            .color(fg)
            .shaping(text::Shaping::Advanced)
            .line_height(1.75)
            .align_x(alignment::Horizontal::Right)
            .width(Length::Fill);
        let number = container(
            text(model::arabic_digits(n))
                .font(font)
                .size((badge * if n > 99 { 0.4 } else { 0.48 }).round())
                .color(if current { p.bg } else { p.muted })
                .shaping(text::Shaping::Advanced),
        )
        .center_x(badge)
        .center_y(badge)
        .style(move |_| container::Style {
            background: current.then_some(Background::Color(p.accent)),
            border: Border {
                color: if current { p.accent } else { p.soft(p.fg, 0.3) },
                width: 1.0,
                radius: (badge / 2.0).into(),
            },
            ..container::Style::default()
        });
        let mut inner =
            column![row![words, number].spacing(12).align_y(Alignment::Start)].spacing(6);
        if live {
            let prog = app.progress();
            let filled = (prog * 1000.0).round() as u16;
            inner = inner.push(row![
                space::horizontal().width(Length::FillPortion(1000 - filled.min(1000))),
                container(space::horizontal())
                    .height(3)
                    .width(Length::FillPortion(filled.max(1)))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.accent)),
                        border: border::rounded(2),
                        ..container::Style::default()
                    }),
            ]);
        }
        let bg = if current {
            Some(Background::Color(
                p.soft(p.accent, if live { 0.16 } else { 0.08 }),
            ))
        } else if hovered {
            Some(Background::Color(p.soft(p.fg, 0.05)))
        } else {
            None
        };
        let row_box = container(inner)
            .padding([10, 12])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: bg,
                border: Border {
                    color: if current {
                        p.soft(p.accent, if live { 0.6 } else { 0.3 })
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if current { 1.0 } else { 0.0 },
                    radius: 6.0.into(),
                },
                ..container::Style::default()
            });
        let area = mouse_area(row_box)
            .on_press(Message::ClickAyah(n))
            .on_enter(Message::HoverEnter(n))
            .on_exit(Message::HoverExit(n))
            .interaction(mouse::Interaction::Pointer);
        list = list.push(
            sensor(area)
                .on_show(move |sz| Message::RowSize(n, sz))
                .on_resize(move |sz| Message::RowSize(n, sz))
                .anticipate(MEASURE_ALL)
                .key((text_data.surah, n)),
        );
    }

    container(
        scrollable(list)
            .id(AYAT_ID)
            .on_scroll(Message::Scrolled)
            .height(Length::Fill)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(frame)
    .into()
}

pub fn status_line(app: &App) -> String {
    if app.audio_error {
        return app.t("error.audio");
    }
    let mut s = app.ta(
        "status.position",
        &[
            &app.num(app.state.ayah),
            &app.num(app.count()),
            model::reciter_name(&app.state.reciter, app.arabic()),
        ],
    );
    if app.play == Play::Buffering {
        s.push_str("  ·  ");
        s.push_str(&app.t("status.buffering"));
    }
    match (app.sleep, app.sleep_remaining_ms()) {
        (Sleep::Minutes(_), Some(ms)) => {
            s.push_str("  ·  ");
            s.push_str(&app.ta("sleep.left", &[&model::format_countdown(ms)]));
        }
        (Sleep::SurahEnd, _) => {
            s.push_str("  ·  ");
            s.push_str(&app.t("sleep.atSurahEnd"));
        }
        _ => {}
    }
    s
}

fn sleep_tip(app: &App) -> String {
    match app.sleep {
        Sleep::Off => app.t("sleep.off"),
        Sleep::SurahEnd => app.t("sleep.atSurahEnd"),
        Sleep::Minutes(m) => app.ta("sleep.minutes", &[&app.num(m)]),
    }
}

fn transport(app: &App) -> Element<'_, Message> {
    let p = app.palette;
    let dimc = p.soft(p.fg, 0.45);
    let count = app.count();
    let repeat_icon = if app.state.repeat == Repeat::Ayah {
        Icon::RepeatOne
    } else {
        Icon::Repeat
    };
    let playing = app.playing();
    let play_btn = tooltip(
        button(icon(
            if playing { Icon::Pause } else { Icon::Play },
            p.bg,
            22.0,
        ))
        .padding(11)
        .style(move |_, st| button::Style {
            background: Some(Background::Color(match st {
                button::Status::Hovered => mix(p.accent, p.fg, 0.15),
                button::Status::Pressed => mix(p.accent, p.bg, 0.2),
                _ => p.accent,
            })),
            border: border::rounded(24),
            ..button::Style::default()
        })
        .on_press(Message::PlayPause),
        container(text(app.t(if playing { "pause" } else { "play" })).size(12))
            .padding([4, 8])
            .style(tip_style(p)),
        tooltip::Position::Top,
    );
    let buttons = row![
        icon_button(
            app,
            Icon::Moon,
            if app.sleep == Sleep::Off {
                dimc
            } else {
                p.accent
            },
            18.0,
            Some(Message::CycleSleep),
            sleep_tip(app)
        ),
        icon_button(
            app,
            repeat_icon,
            if app.state.repeat == Repeat::Off {
                dimc
            } else {
                p.accent
            },
            18.0,
            Some(Message::CycleRepeat),
            app.t(&format!("repeat.{}", app.state.repeat.key()))
        ),
        icon_button(
            app,
            Icon::PrevSurah,
            p.fg,
            16.0,
            Some(Message::SurahStep(-1)),
            "P".into()
        ),
        icon_button(
            app,
            Icon::Prev,
            if app.state.ayah > 1 { p.fg } else { dimc },
            18.0,
            Some(Message::Step(-1)),
            app.t("prev")
        ),
        play_btn,
        icon_button(
            app,
            Icon::Next,
            if app.state.ayah < count { p.fg } else { dimc },
            18.0,
            Some(Message::Step(1)),
            app.t("next")
        ),
        icon_button(
            app,
            Icon::NextSurah,
            p.fg,
            16.0,
            Some(Message::SurahStep(1)),
            "N".into()
        ),
        icon_button(
            app,
            Icon::Stop,
            if app.started() { p.fg } else { dimc },
            16.0,
            Some(Message::Stop),
            app.t("stop")
        ),
        icon_button(
            app,
            Icon::AutoNext,
            if app.state.auto_next { p.accent } else { dimc },
            18.0,
            Some(Message::SetAutoNext(!app.state.auto_next)),
            app.t(if app.state.auto_next {
                "autoNext.on"
            } else {
                "autoNext.off"
            })
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center);
    column![
        text(status_line(app))
            .size(12.5)
            .color(if app.audio_error { p.red } else { p.muted })
            .width(Length::Fill)
            .align_x(alignment::Horizontal::Center),
        container(buttons).center_x(Length::Fill),
    ]
    .spacing(6)
    .into()
}

// ---------- The mini player ----------

pub fn mini(app: &App) -> Element<'_, Message> {
    let p = app.palette;
    let playing = app.playing();
    let title = format!(
        "{} · {}",
        app.surah_name(app.state.surah),
        app.ta(
            "tafsir.ayah",
            &[
                app.t("surah.ayat").replace("%1", "").trim(),
                &app.num(app.state.ayah)
            ]
        )
    );
    let _ = title;
    let heading = format!(
        "{} {}",
        app.surah_name(app.state.surah),
        app.num(app.state.ayah)
    );
    let info = column![
        ui_text(app, heading).size(15),
        ui_text(app, status_line(app))
            .size(11.5)
            .color(if app.audio_error { p.red } else { p.muted }),
        thin_bar(p, app.progress()),
    ]
    .spacing(4)
    .width(Length::Fill);
    let play = button(icon(
        if playing { Icon::Pause } else { Icon::Play },
        p.bg,
        20.0,
    ))
    .padding(10)
    .style(move |_, st| button::Style {
        background: Some(Background::Color(if st == button::Status::Hovered {
            mix(p.accent, p.fg, 0.15)
        } else {
            p.accent
        })),
        border: border::rounded(22),
        ..button::Style::default()
    })
    .on_press(Message::PlayPause);
    let controls = row![
        icon_button(
            app,
            Icon::Prev,
            p.fg,
            16.0,
            Some(Message::Step(-1)),
            app.t("prev")
        ),
        play,
        icon_button(
            app,
            Icon::Next,
            p.fg,
            16.0,
            Some(Message::Step(1)),
            app.t("next")
        ),
        icon_button(
            app,
            Icon::Stop,
            p.fg,
            14.0,
            Some(Message::Stop),
            app.t("stop")
        ),
        icon_button(
            app,
            Icon::Expand,
            p.fg,
            15.0,
            Some(Message::ShowMain),
            app.t("mini.expand")
        ),
    ]
    .spacing(2)
    .align_y(Alignment::Center);
    let body = column![info, container(controls).center_x(Length::Fill)].spacing(8);
    container(body)
        .padding(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(p.bg)),
            text_color: Some(p.fg),
            ..container::Style::default()
        })
        .into()
}
