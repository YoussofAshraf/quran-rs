//! The tafseer card: badges, word by word, al-Muyassar, the translation and
//! Ibn Kathir in English and Arabic, all as plain text. Every English part
//! sits with its Arabic.

use iced::widget::{Column, button, column, container, mouse_area, row, rule, scrollable, text};
use iced::{Alignment, Background, Border, Element, Font, Length, Padding, Theme, alignment};

use quran::data;
use quran::tafsir::{self, Block, TafsirError};

use super::icons::Icon;
use super::view::{self, CARD_W, NASKH, dim, icon_button, line, outlined, panel, quran_font};
use super::{App, Card, Message};

const PREVIEW_EN: usize = 900;
const PREVIEW_AR: usize = 700;

fn arabic<'a>(s: impl text::IntoFragment<'a>, size: f32) -> text::Text<'a> {
    text(s)
        .font(NASKH)
        .size(size)
        .shaping(text::Shaping::Advanced)
        .line_height(1.6)
        .width(Length::Fill)
        .align_x(alignment::Horizontal::Right)
}

fn english<'a>(s: impl text::IntoFragment<'a>, size: f32) -> text::Text<'a> {
    text(s).size(size).line_height(1.45).width(Length::Fill)
}

/// A bilingual heading such as "التفسير الميسر · Tafsir al-Muyassar".
fn heading<'a>(app: &App, key: &str) -> Element<'a, Message> {
    text(app.t(key))
        .size(13)
        .color(app.palette.accent)
        .shaping(text::Shaping::Advanced)
        .width(Length::Fill)
        .align_x(view::ui_align(app))
        .into()
}

fn badge<'a>(app: &App, s: String, strong: bool) -> Element<'a, Message> {
    let p = app.palette;
    container(
        text(s)
            .size(12)
            .shaping(text::Shaping::Advanced)
            .color(if strong { p.accent } else { p.fg }),
    )
    .padding([3, 8])
    .style(move |_: &Theme| container::Style {
        background: Some(Background::Color(
            p.soft(if strong { p.accent } else { p.fg }, 0.08),
        )),
        border: Border {
            color: p.soft(if strong { p.accent } else { p.fg }, 0.25),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn blocks<'a>(app: &App, list: &[Block]) -> Column<'a, Message> {
    let p = app.palette;
    let mut col = Column::new().spacing(8);
    for b in list {
        let el: Element<Message> = if b.arabic {
            arabic(b.text.clone(), if b.heading { 16.0 } else { 15.0 })
                .color(if b.heading { p.accent } else { p.fg })
                .into()
        } else if b.heading {
            english(b.text.clone(), 13.5)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::DEFAULT
                })
                .into()
        } else {
            english(b.text.clone(), 13.5).into()
        };
        col = col.push(el);
    }
    col
}

fn section<'a>(
    app: &App,
    key: &str,
    body: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![heading(app, key), body.into()].spacing(6).into()
}

pub fn view(app: &App, c: Card) -> Element<'_, Message> {
    let p = app.palette;
    let surah = data::surah(c.surah);

    let title = column![
        text(app.t("tafsir.title"))
            .size(15)
            .shaping(text::Shaping::Advanced)
            .width(Length::Fill)
            .align_x(view::ui_align(app)),
        dim(
            app,
            app.ta("tafsir.ayah", &[&app.surah_name(c.surah), &app.num(c.ayah)])
        )
        .width(Length::Fill)
        .align_x(view::ui_align(app)),
    ]
    .spacing(2)
    .width(Length::Fill);
    let head = line(
        app,
        vec![
            title.into(),
            icon_button(
                app,
                Icon::Pin,
                if c.pinned { p.accent } else { p.muted },
                16.0,
                Some(Message::PinCard),
                app.t(if c.pinned {
                    "tafsir.unpin"
                } else {
                    "tafsir.pin"
                }),
            ),
            icon_button(
                app,
                Icon::Close,
                p.fg,
                16.0,
                Some(Message::CloseCard),
                app.t("tafsir.close"),
            ),
        ],
    )
    .spacing(2);

    let mut body = Column::new().spacing(16).padding(Padding {
        right: 12.0,
        left: 2.0,
        top: 4.0,
        bottom: 8.0,
    });

    // The ayah itself, when the surah is loaded.
    if let Some(a) = app
        .text()
        .filter(|t| t.surah == c.surah)
        .and_then(|t| t.ayat.get(usize::from(c.ayah).saturating_sub(1)))
    {
        body = body.push(
            text(format!(
                "{} ﴿{}﴾",
                a.text,
                quran::model::arabic_digits(c.ayah)
            ))
            .font(quran_font(app))
            .size(22.0 * app.state.font_scale.min(1.4))
            .shaping(text::Shaping::Advanced)
            .line_height(1.8)
            .width(Length::Fill)
            .align_x(alignment::Horizontal::Right),
        );
    }

    match app.tafsir(c.surah, c.ayah) {
        Some(t) => {
            let mut badges = vec![
                badge(app, app.ta("tafsir.juz", &[&t.juz.to_string()]), false),
                badge(app, app.ta("tafsir.hizb", &[&t.hizb.to_string()]), false),
                badge(app, app.ta("tafsir.page", &[&t.page.to_string()]), false),
            ];
            if t.sajda {
                badges.push(badge(app, app.t("tafsir.sajda"), true));
            }
            badges.push(badge(
                app,
                app.t(if surah.meccan {
                    "tafsir.meccan"
                } else {
                    "tafsir.medinan"
                }),
                false,
            ));
            if app.lang.rtl() {
                badges.reverse();
            }
            body = body.push(
                iced::widget::Row::with_children(badges)
                    .spacing(6)
                    .wrap()
                    .vertical_spacing(6),
            );

            if !t.words.is_empty() {
                let mut chips: Vec<Element<Message>> = t
                    .words
                    .iter()
                    .map(|w| {
                        container(
                            column![
                                text(w.ar.clone())
                                    .font(quran_font(app))
                                    .size(19)
                                    .line_height(text::LineHeight::Relative(1.9))
                                    .shaping(text::Shaping::Advanced),
                                text(w.en.clone()).size(11.5),
                                text(w.tr.clone()).size(10.5).color(p.muted),
                            ]
                            .spacing(2)
                            .align_x(Alignment::Center),
                        )
                        .padding([4, 7])
                        .style(move |_: &Theme| container::Style {
                            background: Some(Background::Color(p.soft(p.fg, 0.04))),
                            border: Border {
                                color: p.soft(p.fg, 0.1),
                                width: 1.0,
                                radius: 6.0.into(),
                            },
                            ..container::Style::default()
                        })
                        .into()
                    })
                    .collect();
                // Words run right to left, as in the mushaf.
                chips.reverse();
                let wrap = container(
                    iced::widget::Row::with_children(chips)
                        .spacing(5)
                        .wrap()
                        .vertical_spacing(5)
                        .align_x(alignment::Horizontal::Right),
                )
                .width(Length::Fill)
                .align_x(alignment::Horizontal::Right);
                body = body.push(section(app, "tafsir.words", wrap));
            }
            if !t.muyassar.is_empty() {
                body = body.push(section(
                    app,
                    "tafsir.muyassar",
                    arabic(t.muyassar.clone(), 16.0),
                ));
            }
            if !t.translation.is_empty() {
                body = body.push(section(
                    app,
                    "tafsir.translation",
                    english(t.translation.clone(), 14.0),
                ));
            }
            if !t.kathir.is_empty() {
                let shown = if c.more_en {
                    &t.kathir[..]
                } else {
                    tafsir::preview_blocks(&t.kathir, PREVIEW_EN)
                };
                let mut col = Column::new().spacing(8);
                if t.kathir_from != t.kathir_to {
                    col = col.push(
                        dim(
                            app,
                            app.ta(
                                "tafsir.covers",
                                &[&t.kathir_from.to_string(), &t.kathir_to.to_string()],
                            ),
                        )
                        .shaping(text::Shaping::Advanced),
                    );
                }
                col = col.push(blocks(app, shown));
                if shown.len() < t.kathir.len() || c.more_en {
                    col = col.push(more_button(
                        app,
                        if c.more_en {
                            "tafsir.less"
                        } else {
                            "tafsir.more"
                        },
                        Message::MoreEn,
                    ));
                }
                body = body.push(section(app, "tafsir.kathir", col));
            }
            if !t.kathir_ar.is_empty() {
                let shown = if c.more_ar {
                    &t.kathir_ar[..]
                } else {
                    tafsir::preview_blocks(&t.kathir_ar, PREVIEW_AR)
                };
                let mut col = Column::new().spacing(8).push(blocks(app, shown));
                if shown.len() < t.kathir_ar.len() || c.more_ar {
                    col = col.push(more_button(
                        app,
                        if c.more_ar {
                            "tafsir.less"
                        } else {
                            "tafsir.moreAr"
                        },
                        Message::MoreAr,
                    ));
                }
                body = body.push(section(app, "tafsir.kathirAr", col));
            }
            body = body.push(rule::horizontal(1).style(move |_: &Theme| rule::Style {
                color: p.line(),
                radius: 0.0.into(),
                fill_mode: rule::FillMode::Full,
                snap: true,
            }));
            body = body.push(
                dim(app, app.t("tafsir.sources"))
                    .size(11.5)
                    .width(Length::Fill),
            );
            body = body.push(arabic(app.t("tafsir.sourcesAr"), 12.5).color(p.muted));
        }
        None => {
            let key = match app.tafsir_error {
                Some((k, TafsirError::Network)) if k == (c.surah, c.ayah) => {
                    Some("tafsir.error.network")
                }
                Some((k, TafsirError::Data)) if k == (c.surah, c.ayah) => Some("tafsir.error.data"),
                _ => None,
            };
            match key {
                Some(k) => {
                    let s = app.t(k);
                    let (ar, en) = s.split_once('\n').unwrap_or((&s, ""));
                    body = body.push(arabic(ar.to_string(), 15.0).color(p.red));
                    body = body.push(english(en.to_string(), 13.5).color(p.red));
                }
                None => {
                    let s = app.t("tafsir.loading");
                    let (ar, en) = s.split_once('\n').unwrap_or((&s, ""));
                    body = body.push(arabic(ar.to_string(), 15.0).color(p.muted));
                    body = body.push(english(en.to_string(), 13.5).color(p.muted));
                }
            }
        }
    }

    let card = container(column![head, scrollable(body).height(Length::Fill)].spacing(8))
        .padding(12)
        .width(Length::Fixed(CARD_W.min(app.width * 0.92)))
        .height(Length::Fill)
        .style(panel(p));
    mouse_area(card)
        .on_enter(Message::CardEnter)
        .on_exit(Message::CardExit)
        .into()
}

fn more_button<'a>(app: &App, key: &str, m: Message) -> Element<'a, Message> {
    row![
        button(text(app.t(key)).size(12.5).shaping(text::Shaping::Advanced))
            .padding([5, 10])
            .style(outlined(app.palette, false))
            .on_press(m)
    ]
    .into()
}
