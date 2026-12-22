//! The settings page, shown in place of the ayat.

use iced::widget::{
    Column, button, column, container, pick_list, rule, scrollable, slider, text, text_input,
    toggler,
};
use iced::{Alignment, Element, Length, Padding, Theme};

use quran::model::{self, Repeat};
use quran::storage::{LangChoice, QuranFont, ThemeChoice};

use super::icons::Icon;
use super::view::{
    day_name, day_names, dim, icon_button, line, outlined, panel, ui_align, ui_text,
};
use super::{App, Choice, Message};

fn heading<'a>(app: &App, s: String) -> Element<'a, Message> {
    ui_text(app, s).size(15).color(app.palette.accent).into()
}

fn switch<'a>(
    app: &App,
    on: bool,
    label: String,
    desc: Option<String>,
    f: fn(bool) -> Message,
) -> Element<'a, Message> {
    let mut words = column![ui_text(app, label).size(14)]
        .spacing(2)
        .width(Length::Fill);
    if let Some(d) = desc {
        words = words.push(dim(app, d).width(Length::Fill).align_x(ui_align(app)));
    }
    line(
        app,
        vec![words.into(), toggler(on).on_toggle(f).size(20).into()],
    )
    .spacing(12)
    .into()
}

fn field<'a>(app: &App, label: String, control: Element<'a, Message>) -> Element<'a, Message> {
    line(
        app,
        vec![
            ui_text(app, label).size(14).into(),
            container(control).width(240).into(),
        ],
    )
    .spacing(12)
    .into()
}

fn rule_line<'a>(app: &App) -> Element<'a, Message> {
    let p = app.palette;
    rule::horizontal(1)
        .style(move |_: &Theme| rule::Style {
            color: p.line(),
            radius: 0.0.into(),
            fill_mode: rule::FillMode::Full,
            snap: true,
        })
        .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = app.palette;
    let r = &app.state.reminders;

    // Playback.
    let mut playback = column![
        heading(app, app.t("settings.playback")),
        switch(
            app,
            app.state.auto_next,
            app.t("autoNext.label"),
            Some(app.t("autoNext.desc")),
            Message::SetAutoNext
        ),
        line(
            app,
            vec![
                ui_text(app, app.t(&format!("repeat.{}", app.state.repeat.key())))
                    .size(14)
                    .into(),
                iced::widget::space::horizontal().into(),
                icon_button(
                    app,
                    if app.state.repeat == Repeat::Ayah {
                        Icon::RepeatOne
                    } else {
                        Icon::Repeat
                    },
                    if app.state.repeat == Repeat::Off {
                        p.muted
                    } else {
                        p.accent
                    },
                    16.0,
                    Some(Message::CycleRepeat),
                    app.t(&format!("repeat.{}", app.state.repeat.key()))
                ),
            ],
        ),
        field(
            app,
            app.t("settings.volume"),
            slider(0.0..=1.0, app.config.volume, Message::SetVolume)
                .step(0.05_f32)
                .into(),
        ),
    ]
    .spacing(12);
    playback = playback.push(switch(
        app,
        app.config.close_to_tray,
        app.t("close.toTray"),
        None,
        Message::SetCloseToTray,
    ));

    // Interface.
    let langs = vec![
        Choice {
            value: LangChoice::Auto,
            label: app.t("lang.auto"),
        },
        Choice {
            value: LangChoice::En,
            label: "English".to_string(),
        },
        Choice {
            value: LangChoice::Ar,
            label: "العربية".to_string(),
        },
    ];
    let themes = vec![
        Choice {
            value: ThemeChoice::Auto,
            label: app.t("theme.auto"),
        },
        Choice {
            value: ThemeChoice::Dark,
            label: app.t("theme.dark"),
        },
        Choice {
            value: ThemeChoice::Light,
            label: app.t("theme.light"),
        },
    ];
    let fonts = vec![
        Choice {
            value: QuranFont::Amiri,
            label: "Amiri Quran".to_string(),
        },
        Choice {
            value: QuranFont::Naskh,
            label: "Noto Naskh Arabic".to_string(),
        },
    ];
    let size_row = line(
        app,
        vec![
            icon_button(
                app,
                Icon::Minus,
                p.fg,
                14.0,
                Some(Message::Font(-1)),
                app.t("font.smaller"),
            ),
            text(format!(
                "{}{}",
                app.num((app.state.font_scale * 100.0).round() as u32),
                if app.lang.rtl() { "٪" } else { "%" }
            ))
            .size(14)
            .into(),
            icon_button(
                app,
                Icon::Plus,
                p.fg,
                14.0,
                Some(Message::Font(1)),
                app.t("font.larger"),
            ),
        ],
    )
    .spacing(4);
    let interface = column![
        heading(app, app.t("settings.interface")),
        field(
            app,
            app.t("settings.language"),
            pick(langs, app.config.language, Message::SetLang)
        ),
        field(
            app,
            app.t("settings.theme"),
            pick(themes, app.config.theme, Message::SetTheme)
        ),
        field(app, app.t("pick.reciter"), {
            let opts = app.reciter_options();
            let sel = opts.iter().find(|c| c.value == app.state.reciter).cloned();
            pick_list(opts, sel, Message::PickReciter)
                .width(Length::Fill)
                .text_size(14)
                .into()
        }),
        field(
            app,
            "Quran font · خط المصحف".to_string(),
            pick(fonts, app.config.quran_font, Message::SetQuranFont)
        ),
        line(
            app,
            vec![
                ui_text(
                    app,
                    format!("{} / {}", app.t("font.smaller"), app.t("font.larger"))
                )
                .size(14)
                .into(),
                size_row.into()
            ]
        ),
        switch(
            app,
            app.state.tafsir_hover,
            app.t("tafsir.hoverLabel"),
            Some(app.t("tafsir.hoverDesc")),
            Message::SetTafsirHover
        ),
    ]
    .spacing(12);

    // Today's target.
    let t = app.state.target;
    let stepper = line(
        app,
        vec![
            icon_button(
                app,
                Icon::Minus,
                p.fg,
                14.0,
                (t > 1).then_some(Message::SetTarget(t - 1)),
                String::new(),
            ),
            text(app.num(t))
                .size(15)
                .width(36)
                .align_x(iced::alignment::Horizontal::Center)
                .into(),
            icon_button(
                app,
                Icon::Plus,
                p.fg,
                14.0,
                (t < 60).then_some(Message::SetTarget(t + 1)),
                String::new(),
            ),
        ],
    )
    .spacing(2);
    let target = column![
        heading(app, app.t("target.title")),
        line(
            app,
            vec![
                ui_text(app, app.t("target.perDay")).size(14).into(),
                stepper.into()
            ]
        ),
        dim(app, app.t("target.howCounted"))
            .width(Length::Fill)
            .align_x(ui_align(app)),
        line(
            app,
            vec![
                button(text(app.t("target.reset")).size(13))
                    .padding([5, 12])
                    .style(outlined(p, false))
                    .on_press(Message::ResetToday)
                    .into(),
                iced::widget::space::horizontal().into(),
            ],
        ),
    ]
    .spacing(12);

    // Reminders.
    let mut reminders = column![
        heading(app, app.t("reminder.section")),
        switch(
            app,
            r.enabled,
            app.t("reminder.enabled"),
            Some(app.t("reminder.desc")),
            Message::SetReminders
        ),
    ]
    .spacing(12);
    if let Some(at) = app.next_reminder {
        let when = format!("{} {}", day_name(app, at.date()), at.format("%H:%M"));
        reminders = reminders.push(
            dim(app, app.ta("reminder.next", &[&when]))
                .width(Length::Fill)
                .align_x(ui_align(app)),
        );
    }
    let mut times: Vec<Element<Message>> = r
        .times
        .iter()
        .enumerate()
        .map(|(i, tm)| {
            container(
                line(
                    app,
                    vec![
                        text(tm.clone()).size(14).into(),
                        icon_button(
                            app,
                            Icon::Close,
                            p.muted,
                            12.0,
                            Some(Message::RemoveTime(i)),
                            app.t("reminder.remove"),
                        ),
                    ],
                )
                .spacing(0),
            )
            .padding(Padding {
                left: 10.0,
                right: 2.0,
                top: 0.0,
                bottom: 0.0,
            })
            .style(panel(p))
            .into()
        })
        .collect();
    let valid = model::parse_time(app.new_time.trim()).is_some();
    times.push(
        text_input("HH:MM", &app.new_time)
            .on_input(Message::NewTime)
            .on_submit(Message::AddTime)
            .width(90)
            .size(14)
            .padding(6)
            .into(),
    );
    times.push(
        button(text(app.t("reminder.add")).size(13))
            .padding([6, 12])
            .style(outlined(p, valid))
            .on_press_maybe(valid.then_some(Message::AddTime))
            .into(),
    );
    if app.lang.rtl() {
        times.reverse();
    }
    reminders = reminders.push(line(
        app,
        vec![ui_text(app, app.t("reminder.times")).size(14).into()],
    ));
    reminders = reminders.push(
        iced::widget::Row::with_children(times)
            .spacing(6)
            .wrap()
            .vertical_spacing(6)
            .align_x(ui_align(app)),
    );
    let names = day_names(app);
    let days: Vec<Element<Message>> = (0..7)
        .map(|i| {
            button(text(names[i]).size(13))
                .padding([5, 9])
                .style(outlined(p, r.days[i]))
                .on_press(Message::ToggleDay(i))
                .into()
        })
        .collect();
    reminders = reminders.push(line(
        app,
        vec![ui_text(app, app.t("reminder.days")).size(14).into()],
    ));
    reminders = reminders.push(line(app, days).spacing(4));
    reminders = reminders.push(ui_text(app, app.t("reminder.message")).size(14));
    reminders = reminders.push(
        text_input(&app.t("reminder.messageHint"), &r.message)
            .on_input(Message::SetReminderText)
            .size(14)
            .padding(8)
            .align_x(ui_align(app)),
    );
    reminders = reminders.push(switch(
        app,
        r.skip_when_done,
        app.t("reminder.skipWhenDone"),
        None,
        Message::SetSkipWhenDone,
    ));
    reminders = reminders.push(switch(
        app,
        r.kahf,
        app.t("reminder.kahfToggle"),
        Some(app.t("reminder.kahfDesc")),
        Message::SetKahf,
    ));
    reminders = reminders.push(line(
        app,
        vec![
            button(text(app.t("reminder.test")).size(13))
                .padding([5, 12])
                .style(outlined(p, false))
                .on_press(Message::TestReminder)
                .into(),
            iced::widget::space::horizontal().into(),
        ],
    ));

    let keys = column![
        heading(app, app.t("settings.keys")),
        dim(app, app.t("settings.keysHelp"))
            .size(13)
            .width(Length::Fill)
            .align_x(ui_align(app)),
    ]
    .spacing(8);

    let storage = dim(app, app.ta("settings.storage", &[&app.storage_dir()]))
        .width(Length::Fill)
        .align_x(ui_align(app));

    let page = Column::new()
        .push(playback)
        .push(rule_line(app))
        .push(interface)
        .push(rule_line(app))
        .push(target)
        .push(rule_line(app))
        .push(reminders)
        .push(rule_line(app))
        .push(keys)
        .push(storage)
        .spacing(18)
        .padding(Padding {
            top: 16.0,
            bottom: 24.0,
            left: 18.0,
            right: 22.0,
        })
        .max_width(720)
        .align_x(Alignment::Start);

    container(
        scrollable(container(page).center_x(Length::Fill))
            .id(super::SETTINGS_ID)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(panel(p))
    .into()
}

fn pick<'a, T>(
    options: Vec<Choice<T>>,
    current: T,
    f: fn(Choice<T>) -> Message,
) -> Element<'a, Message>
where
    T: PartialEq + Clone + 'a,
    Choice<T>: std::fmt::Display,
{
    let selected = options.iter().find(|c| c.value == current).cloned();
    pick_list(options, selected, f)
        .width(Length::Fill)
        .text_size(14)
        .into()
}
