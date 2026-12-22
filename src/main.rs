// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;

use app::App;

fn main() -> iced::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    iced::daemon(App::boot, App::update, app::view)
        .title(App::title)
        .theme(app::theme)
        .subscription(App::subscription)
        .font(include_bytes!("../assets/fonts/AmiriQuran.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/NotoNaskhArabic-Regular.ttf").as_slice())
        .run()
}
