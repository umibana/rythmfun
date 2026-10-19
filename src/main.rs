mod app;
mod backend;
mod controller_binding;
mod game_priority;
mod hid_profile;
mod input;
mod maimai;
mod nav;
mod sound;
mod wallpaper;

use app::App;
use leptos::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App)
}
