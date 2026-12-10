mod app;
mod weather;
mod sonos;
mod remote_control;
mod launch_dialog;
mod backend;
mod game_audio;
mod controller_binding;
mod game_priority;
mod hid_profile;
mod input;
mod yuancon_navigation;
mod io4_report;
mod maimai;
mod nav;
mod noron_display;
mod sound;
mod wallpaper;

use app::App;
use leptos::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App)
}
