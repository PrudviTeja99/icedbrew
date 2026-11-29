mod brew;
mod catalog;
mod config;
mod icons;
mod types;
mod ui;
mod updater;

use ui::BrewLinuxApp;

fn main() -> iced::Result {
    iced::application(
        BrewLinuxApp::title,
        BrewLinuxApp::update,
        BrewLinuxApp::view,
    )
    .subscription(BrewLinuxApp::subscription)
    .theme(BrewLinuxApp::theme)
    .window_size((1200.0, 780.0))
    .run_with(BrewLinuxApp::boot)
}
