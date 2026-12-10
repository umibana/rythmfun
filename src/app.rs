use crate::backend::{self, Card, Cards, Display, Game};
use crate::input;
use crate::nav::{Action, Nav, Outcome, Tab, Zone};
use crate::sound;
use crate::controller_binding::ControllerBinding;
use crate::game_priority;
use crate::launch_dialog::Choice;
use leptos::{prelude::*, task::spawn_local};
use std::time::Duration;
use web_sys::HtmlInputElement;
use wasm_bindgen::JsCast;

#[derive(Clone)]
struct LaunchConfirmation { game: Game, reason: String }

fn viewport_size() -> (f64, f64) {
    (window().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1280.0),
     window().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(720.0))
}

#[component]
pub fn App() -> impl IntoView {
    let games = RwSignal::new(Vec::<Game>::new());
    let nav = RwSignal::new(Nav::default());
    let status = RwSignal::new(None::<(String, bool)>); // (message, is_error)
    let hid_name = RwSignal::new(None::<String>);
    let hid_raw = RwSignal::new(String::new());
    let controller_status = RwSignal::new(String::new());
    let io4_buttons = RwSignal::new(None::<[bool; 8]>);
    let ndx_connected = RwSignal::new(false);
    let viewport = RwSignal::new(viewport_size());
    let _ = window_event_listener(leptos::ev::resize, move |_| viewport.set(viewport_size()));
    let launching = RwSignal::new(None::<usize>);
    let playing = RwSignal::new(false);
    let close_pending = RwSignal::new(false);
    let closing = RwSignal::new(false);
    let active_game = RwSignal::new(String::new());
    let confirm_close = Callback::new(move |()| {
        close_pending.set(false);
        if !playing.get_untracked() || closing.get_untracked() { return; }
        closing.set(true);
        spawn_local(async move {
            if let Err(e) = backend::stop_game().await {
                closing.set(false);
                status.set(Some((format!("No se pudo cerrar el juego: {e}"), true)));
            }
        });
    });
    Effect::new(move |_| {
        if close_pending.get() {
            if let Some(button) = document().get_element_by_id("close-cancel").and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
                let _ = button.focus();
            }
        }
    });
    let prefs = RwSignal::new(None::<backend::Prefs>);
    let noron_active = Memo::new(move |_| prefs.with(|p| p.as_ref().is_some_and(|p| p.noron_display.active(ndx_connected.get()))));
    crate::sonos::init(noron_active);
    spawn_local(async move {
        match backend::load_prefs().await {
            Ok(p) => prefs.set(Some(p)),
            Err(e) => status.set(Some((format!("No se pudieron cargar las preferencias: {e}"), true))),
        }
    });
    let save_prefs = Callback::new(move |mut p: backend::Prefs| {
        p.noron_display = p.noron_display.normalized();
        prefs.set(Some(p));
        spawn_local(async move {
            if let Err(e) = backend::save_prefs(p).await {
                status.set(Some((format!("No se pudo guardar: {e}"), true)));
            }
        });
    });
    let toggle_fullscreen = Callback::new(move |()| {
        if playing.get_untracked() { return; }
        if let Some(mut p) = prefs.get_untracked() {
            p.fullscreen = !p.fullscreen;
            save_prefs.run(p);
        }
    });
    Effect::new(move |previous: Option<bool>| {
        let automatic = ndx_connected.get() && prefs.with(|p| p.as_ref().is_some_and(|p| p.noron_display.automatic));
        // Enter fullscreen on activation, not on every preference change: F11 remains usable.
        if automatic && previous != Some(true) && !playing.get_untracked() {
            if let Some(mut p) = prefs.get_untracked() {
                if !p.fullscreen { p.fullscreen = true; save_prefs.run(p); }
            }
        }
        automatic
    });
    let _ = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "F8" && !e.repeat() && !e.alt_key() && !e.ctrl_key() && !e.meta_key() && !playing.get_untracked() {
            if let Some(mut p) = prefs.get_untracked() {
                p.noron_display.enabled = !noron_active.get_untracked();
                p.noron_display.automatic = false;
                save_prefs.run(p);
                e.prevent_default();
            }
        }
        if backend::is_tauri() && e.key() == "F11" && !e.alt_key() && !e.ctrl_key() && !e.meta_key() {
            e.prevent_default();
            if !e.repeat() { toggle_fullscreen.run(()); }
        }
    });
    let hid_devices = RwSignal::new(Vec::<ControllerBinding>::new());
    let gamepad_devices = RwSignal::new(Vec::<ControllerBinding>::new());
    let controllers = Memo::new(move |_| {
        let mut devices = gamepad_devices.get();
        for hid in hid_devices.get().into_iter().rev() {
            if !devices.iter().any(|d| d.id == hid.id) { devices.insert(0, hid); }
        }
        devices
    });
    let display_games = Memo::new(move |_| {
        let list = games.get();
        let active: Vec<_> = controllers.get().into_iter().map(|d| d.id).collect();
        let bindings: Vec<_> = list.iter().map(|g| g.controller.as_ref().map(|c| c.id.as_str())).collect();
        game_priority::order(&bindings, &active).into_iter().map(|i| list[i].clone()).collect::<Vec<_>>()
    });
    // Choose the newly prioritized first game when the display order changes.
    Effect::new(move |previous: Option<Vec<String>>| {
        let paths = display_games.with(|list| list.iter().map(|g| g.path.clone()).collect::<Vec<_>>());
        if previous.as_ref() != Some(&paths) && !playing.get_untracked() {
            nav.update(|n| n.card = 0);
        }
        paths
    });
    let pending = RwSignal::new(None::<LaunchConfirmation>);
    let launch_choice = RwSignal::new(Choice::Cancel);
    let screen_check = RwSignal::new(None::<Result<backend::DisplayCheck, String>>);
    let checking_screen = RwSignal::new(false);
    let check_epoch = RwSignal::new(0_u64);
    let screen_compatible = move || screen_check.with(|r| r.as_ref().is_some_and(|r| r.as_ref().is_ok_and(|c| c.compatible)));
    let recovery_pending = move || screen_check.with(|r| r.as_ref().is_some_and(|r| r.as_ref().is_ok_and(|c| c.recovery_pending)));
    let wallpaper = RwSignal::new(None::<String>);
    let wallpaper_portrait = RwSignal::new(None::<String>);
    let wallpaper_landscape = RwSignal::new(None::<String>);
    for (signal, orientation) in [
        (wallpaper, None),
        (wallpaper_portrait, Some("portrait")),
        (wallpaper_landscape, Some("landscape")),
    ] {
        spawn_local(async move {
            match backend::load_wallpaper(orientation).await {
                Ok(w) => signal.set(w),
                Err(e) => status.set(Some((format!("No se pudo cargar el fondo: {e}"), true))),
            }
        });
    }
    // Autosave stays off after a failed load so it cannot overwrite the real file.
    let loaded = RwSignal::new(false);

    spawn_local(async move {
        match backend::load_games().await {
            Ok(g) => {
                games.set(g);
                loaded.set(true);
            }
            Err(e) => status.set(Some((format!("No se pudieron cargar los juegos: {e}"), true))),
        }
    });

    let start_game = Callback::new(move |(game, force): (Game, bool)| {
        if playing.get_untracked() { return; }
        sound::play("whoosh", 0.0);
        launching.set(Some(nav.get_untracked().card));
        set_timeout(move || launching.set(None), Duration::from_millis(450));
        status.set(Some((format!("Iniciando {}…", game.name), false)));
        playing.set(true);
        active_game.set(game.name.clone());
        closing.set(false);
        spawn_local(async move {
            match backend::launch(&game, force).await {
                Ok(()) => status.set(None),
                Err(e) => status.set(Some((format!("{}: {e}", game.name), true))),
            }
            playing.set(false);
            close_pending.set(false);
            closing.set(false);
        });
    });
    let answer = Callback::new(move |allow: bool| {
        if allow && (checking_screen.get_untracked() || !screen_compatible() || recovery_pending()) { return; }
        let request = pending.get_untracked();
        check_epoch.update(|n| *n += 1);
        pending.set(None);
        if allow { if let Some(request) = request { start_game.run((request.game, false)); } }
    });
    let force_open = Callback::new(move |()| {
        if checking_screen.get_untracked() || !screen_compatible() || !recovery_pending() { return; }
        let Some(request) = pending.get_untracked() else { return; };
        check_epoch.update(|n| *n += 1);
        pending.set(None);
        start_game.run((request.game, true));
    });
    let choose_answer = Callback::new(move |choice: Choice| {
        let choice = if checking_screen.get_untracked()
            || (choice == Choice::Open && (!screen_compatible() || recovery_pending()))
            || (choice == Choice::Force && (!screen_compatible() || !recovery_pending())) { Choice::Cancel } else { choice };
        launch_choice.set(choice);
        let id = match choice { Choice::Cancel => "launch-cancel", Choice::Retry => "launch-retry", Choice::Open => "launch-open", Choice::Force => "launch-force" };
        if let Some(button) = document().get_element_by_id(id).and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
            let _ = button.focus();
        }
    });
    let retry_screen = Callback::new(move |()| {
        let Some(request) = pending.get_untracked() else { return; };
        check_epoch.update(|n| *n += 1);
        let epoch = check_epoch.get_untracked();
        screen_check.set(None);
        checking_screen.set(true);
        choose_answer.run(Choice::Cancel);
        spawn_local(async move {
            let result = backend::check_game_display(&request.game).await;
            if check_epoch.get_untracked() == epoch && pending.with_untracked(|p| p.as_ref().is_some_and(|p| p.game.path == request.game.path)) {
                screen_check.set(Some(result));
                checking_screen.set(false);
            }
        });
    });
    let confirm_choice = Callback::new(move |()| match launch_choice.get_untracked() {
        Choice::Cancel => answer.run(false),
        Choice::Retry => retry_screen.run(()),
        Choice::Open => answer.run(true),
        Choice::Force => force_open.run(()),
    });
    let dispatch_action = Callback::new(move |(a, cabinet): (Action, bool)| {
        // Gamepad/HID keep arriving while a game runs; don't act on them (Confirm would relaunch).
        if playing.get_untracked() || !document().has_focus().unwrap_or(true) {
            return;
        }
        if pending.with_untracked(Option::is_some) {
            match a {
                Action::Left => choose_answer.run(launch_choice.get_untracked().step(false, checking_screen.get_untracked(), screen_compatible(), recovery_pending())),
                Action::Right => choose_answer.run(launch_choice.get_untracked().step(true, checking_screen.get_untracked(), screen_compatible(), recovery_pending())),
                Action::Back => answer.run(false),
                Action::Confirm => confirm_choice.run(()),
            }
            return;
        }
        // Keyboard retains normal Tab/text-field editing. Cabinet inputs use focus traversal.
        if noron_active.get_untracked() && nav.with_untracked(|n| n.zone == Zone::Bar) {
            if a == Action::Back {
                input::toolbar_action("back");
                nav.update(|n| n.zone = Zone::Content);
                sound::play("release", 0.0);
            } else {
                input::toolbar_action(match a { Action::Left => "left", Action::Right => "right", _ => "confirm" });
                if nav.with_untracked(|n| n.zone == Zone::Content) { input::toolbar_action("back"); }
                sound::play(if a == Action::Confirm { "press" } else { "tick" }, 0.0);
            }
            return;
        }
        if (cabinet || a == Action::Back) && nav.with_untracked(|n| n.zone == Zone::Content && n.tab == Tab::Settings) {
            let action = match a { Action::Left => "left", Action::Right => "right", Action::Back => "back", Action::Confirm => "confirm" };
            if input::settings_action(action) { return; }
        }
        status.set(None);
        let n = display_games.with_untracked(Vec::len);
        let (next, out) = nav.get_untracked().step(a, n);
        nav.set(next);
        if noron_active.get_untracked() && out == Outcome::Back { input::toolbar_action("enter"); }
        let pan = if n > 1 { next.card as f64 / (n - 1) as f64 * 2.0 - 1.0 } else { 0.0 };
        match out {
            Outcome::Moved => sound::play("tick", if next.zone == Zone::Bar { 0.0 } else { pan }),
            Outcome::Confirmed => sound::play("press", 0.0),
            Outcome::Back => sound::play("release", 0.0),
            Outcome::Launch(_) if playing.get_untracked() => {}
            Outcome::Launch(i) => {
                let list = display_games.get_untracked();
                let active: Vec<_> = controllers.get_untracked().into_iter().map(|d| d.id).collect();
                let bindings: Vec<_> = list.iter().map(|g| g.controller.as_ref().map(|c| c.id.as_str())).collect();
                let reason = if game_priority::needs_confirmation(&bindings, &active, i) {
                    let preferred = list.iter().filter(|g| g.controller.as_ref().is_some_and(|c| active.contains(&c.id)))
                        .map(|g| g.name.clone()).collect::<Vec<_>>().join(", ");
                    format!("El control conectado está asociado a {preferred}. ¿Quieres abrir este juego de todos modos?")
                } else {
                    "Selecciona Abrir juego para confirmar. No se iniciará hasta que lo aceptes.".into()
                };
                launch_choice.set(Choice::Cancel);
                screen_check.set(None);
                checking_screen.set(true);
                pending.set(Some(LaunchConfirmation { game: list[i].clone(), reason }));
            }
            Outcome::Nothing => {}
        }
    });

    let on_action = Callback::new(move |a| dispatch_action.run((a, true)));
    let vertical_home = move || {
        let n = nav.get_untracked();
        n.tab == Tab::Home && n.zone == Zone::Content && pending.with_untracked(Option::is_none)
            && (noron_active.get_untracked()
                || window().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1.0)
                    <= window().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(0.0))
    };
    input::keyboard(move |a| dispatch_action.run((a, false)), vertical_home);
    input::gamepad(move |a| on_action.run(a), move |devices| gamepad_devices.set(devices), vertical_home);

    let connect_hid = Callback::new(move |ask: bool| {
        spawn_local(async move {
            match input::hid(ask, move |a| on_action.run(a), move |s| hid_raw.set(s), move |b| {
                if io4_buttons.get_untracked() != Some(b) { io4_buttons.set(Some(b)); }
            },
                move |devices| {
                    let connected = devices.iter().any(|d| d.vendor_id == 0x0ca3 && d.product_id == 0x0021);
                    // Native snapshots enumerate physical presence even while game input is ceded.
                    ndx_connected.set(connected);
                    if !devices.iter().any(|d| d.vendor_id == 0x0ca3 && d.product_id == 0x0021) { io4_buttons.set(None); }
                    let bindings = devices.iter().map(|i: &input::HidInfo| ControllerBinding {
                        id: format!("hid:{:04x}:{:04x}", i.vendor_id, i.product_id), name: i.name.clone(),
                    }).collect::<Vec<_>>();
                    if hid_devices.get_untracked() != bindings { hid_devices.set(bindings); }
                    let name = (!devices.is_empty()).then(|| devices.iter().map(|i| format!("{} ({:04x}:{:04x})", i.name, i.vendor_id, i.product_id)).collect::<Vec<_>>().join(" · "));
                    if hid_name.get_untracked() != name { hid_name.set(name); }
                }, move |s| controller_status.set(s),
            ).await {
                Ok(_) => {}
                // Silent on startup (browser without WebHID); shown when the user clicked.
                Err(e) if ask => status.set(Some((e, true))),
                Err(e) => leptos::logging::log!("HID: {e}"),
            }
        })
    });
    connect_hid.run(false);

    Effect::new(move |_| {
        if pending.with(Option::is_some) {
            retry_screen.run(());
            set_timeout(move || {
                if let Some(button) = document().get_element_by_id("launch-cancel")
                    .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
                    let _ = button.focus();
                }
            }, Duration::ZERO);
        }
    });

    let tab = Memo::new(move |_| nav.get().tab);

    view! {
        <div class="launcher-frame" class:cabinet=move || noron_active.get()
            style=move || { let (w, h) = viewport.get(); prefs.with(|p| p.as_ref().map(|p| p.noron_display.style(w, h)).unwrap_or_default()) }>
        <header class="bar" class:active=move || nav.get().zone == Zone::Bar
            inert=move || pending.with(Option::is_some)>
            <nav aria-label="Secciones">
                <TabButton tab=Tab::Home label="Home" nav/>
                <TabButton tab=Tab::Settings label="Settings" nav/>
            </nav>
            <div class="bar-tools">
                {move || playing.get().then(|| view! {
                    <button disabled=move || closing.get() on:click=move |_| close_pending.set(true)>
                        {move || if closing.get() { "Cerrando…" } else { "Cerrar juego" }}
                    </button>
                })}
                {backend::is_tauri().then(|| view! {
                    <button class="fullscreen-toggle" title="Alternar pantalla completa (F11)"
                        tabindex="-1" on:mousedown=|e| e.prevent_default()
                        aria-label="Alternar pantalla completa" aria-pressed=move || prefs.with(|p| p.as_ref().is_some_and(|p| p.fullscreen)).to_string()
                        prop:disabled=move || prefs.with(Option::is_none)
                        on:click=move |_| toggle_fullscreen.run(())>"⛶"</button>
                })}
                <Clock/>
            </div>
            {move || noron_active.get().then(|| view! { <crate::weather::Weather/> })}
        </header>
        {move || noron_active.get().then(|| view! { <crate::sonos::Sonos playing/> })}
        <div class="launcher-shell" class:noron=move || noron_active.get()
            class:calibrating=move || prefs.with(|p| p.as_ref().is_some_and(|p| p.noron_display.calibration_guide))
        >
        <div class="noron-alignment-guide" aria-hidden="true"><span>"Abertura interior del aro"</span></div>
        <div class="noron-ring-guides" aria-hidden="true">
            {crate::io4_report::NAVIGATION_BUTTONS.into_iter().zip(["←", "→", "↶", "✓"]).map(move |(i, symbol)| {
                let angle = (22.5 + i as f64 * 45.0).to_radians();
                let style = format!("left:{}%;top:{}%;", 50.0 + 44.0 * angle.sin(), 50.0 - 44.0 * angle.cos());
                view! { <span style=style class:pressed=move || io4_buttons.get().is_some_and(|b| b[i])>{symbol}</span> }
            }).collect_view()}
        </div>
        <div
            class="wallpaper"
            class:custom=move || wallpaper.with(Option::is_some)
            style=move || wallpaper.get().map(|w| format!("background-image: url(\"{w}\")")).unwrap_or_default()
        ></div>
        <div
            class="wallpaper wallpaper-portrait"
            class:custom=move || wallpaper_portrait.with(Option::is_some)
            style=move || wallpaper_portrait.get().map(|w| format!("background-image: url(\"{w}\")")).unwrap_or_default()
        ></div>
        <div
            class="wallpaper wallpaper-landscape"
            class:custom=move || wallpaper_landscape.with(Option::is_some)
            style=move || wallpaper_landscape.get().map(|w| format!("background-image: url(\"{w}\")")).unwrap_or_default()
        ></div>
        {move || status.get().map(|(s, err)| view! {
            <p class="status" class:error=err role="status" on:click=move |_| status.set(None)>{s}</p>
        })}
        <main>
            {move || match tab.get() {
                Tab::Home => view! { <Home games=display_games nav on_action launching/> }.into_any(),
                Tab::Settings => view! { <Settings games loaded status wallpaper wallpaper_portrait wallpaper_landscape hid_name hid_raw io4_buttons controller_status connect_hid controllers prefs save_prefs/> }.into_any(),
            }}
        </main>
        <Hints nav hid_name/>
        {move || close_pending.get().then(|| view! {
            <div class="dialog-overlay">
                <section class="launch-dialog" role="alertdialog" aria-modal="true" aria-labelledby="close-title"
                    on:keydown=move |e| {
                        if e.key() == "Escape" { e.prevent_default(); close_pending.set(false); }
                        if e.key() == "Tab" {
                            e.prevent_default();
                            let cancel_focused = document().active_element().is_some_and(|e| e.id() == "close-cancel");
                            let id = if cancel_focused { "close-confirm" } else { "close-cancel" };
                            if let Some(button) = document().get_element_by_id(id).and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) { let _ = button.focus(); }
                        }
                    }>
                    <h2 id="close-title">{move || format!("¿Cerrar {}?", active_game.get())}</h2>
                    <p>"Se terminará el juego. El progreso que no se haya guardado puede perderse."</p>
                    <div class="dialog-actions">
                        <button id="close-cancel" on:click=move |_| close_pending.set(false)>"Cancelar"</button>
                        <button id="close-confirm" on:click=move |_| confirm_close.run(())>"Cerrar juego"</button>
                    </div>
                </section>
            </div>
        })}
        {move || pending.get().map(|request| view! {
            <div class="dialog-overlay">
                <section class="launch-dialog" role="alertdialog" aria-modal="true" aria-labelledby="launch-title" aria-describedby="launch-reason"
                    on:keydown=move |e: leptos::ev::KeyboardEvent| {
                        if e.key() == "Tab" {
                            e.prevent_default();
                            choose_answer.run(launch_choice.get_untracked().step(!e.shift_key(), checking_screen.get_untracked(), screen_compatible(), recovery_pending()));
                            return;
                        }
                        let action = match e.key().as_str() {
                            "ArrowLeft" => Some(Action::Left), "ArrowRight" => Some(Action::Right),
                            "Enter" => Some(Action::Confirm), "Backspace" | "Escape" => Some(Action::Back),
                            _ => None,
                        };
                        if let Some(action) = action {
                            e.prevent_default(); e.stop_propagation();
                            if !e.repeat() { on_action.run(action); }
                        }
                    }
                >
                    <h2 id="launch-title">{format!("¿Abrir {}?", request.game.name)}</h2>
                    <p id="launch-reason">{request.reason}</p>
                    <div class="screen-check" role="status" aria-live="polite" class:compatible=screen_compatible
                        class:incompatible=move || !checking_screen.get() && !screen_compatible()>
                        <strong>{move || if checking_screen.get() { "Comprobando pantalla…" } else if screen_compatible() { "● Pantalla compatible" } else { "● Revisa la pantalla" }}</strong>
                        {move || screen_check.get().map(|result| match result {
                            Ok(check) => view! {
                                <span class="screen-mode">{check.mode}</span>
                                <span class="screen-monitor">{check.monitor}</span>
                                <small>{if check.compatible { check.message } else { "Windows rechaza este modo. Conecta el monitor de este juego y pulsa Reintentar.".into() }}</small>
                            }.into_any(),
                            Err(error) => view! { <small>{error}</small> }.into_any(),
                        })}
                    </div>
                    <Show when=recovery_pending>
                        <p class="note">"Hay una restauración pendiente del monitor anterior. Forzar y abrir juego conservará ese respaldo y usará el monitor actual."</p>
                    </Show>
                    <div class="dialog-actions">
                        <button id="launch-cancel" class:chosen=move || launch_choice.get() == Choice::Cancel on:focus=move |_| launch_choice.set(Choice::Cancel) on:click=move |_| answer.run(false)>"Cancelar"</button>
                        <button id="launch-retry" class:chosen=move || launch_choice.get() == Choice::Retry disabled=move || checking_screen.get()
                            on:focus=move |_| launch_choice.set(Choice::Retry) on:click=move |_| retry_screen.run(())>"Reintentar"</button>
                        <button id="launch-open" class:chosen=move || launch_choice.get() == Choice::Open disabled=move || checking_screen.get() || !screen_compatible() || recovery_pending()
                            on:focus=move |_| launch_choice.set(Choice::Open) on:click=move |_| answer.run(true)>"Abrir juego"</button>
                        <Show when=recovery_pending>
                            <button id="launch-force" class:chosen=move || launch_choice.get() == Choice::Force disabled=move || checking_screen.get() || !screen_compatible()
                                on:focus=move |_| launch_choice.set(Choice::Force) on:click=move |_| force_open.run(())>"Forzar y abrir juego"</button>
                        </Show>
                    </div>
                    <p class="note">"← / → elegir · confirmar aceptar · volver cancelar"</p>
                </section>
            </div>
        })}
        </div>
        </div>
    }
}

/// Bottom bar: what each input does right now.
#[component]
fn Hints(nav: RwSignal<Nav>, hid_name: RwSignal<Option<String>>) -> impl IntoView {
    let tasoller = move || hid_name.with(|name| name.as_ref().is_some_and(|n| n.contains("TASOLLER")));
    let ndx = move || hid_name.with(|name| name.as_ref().is_some_and(|n| n.contains("NoronDX")));
    let hints = move || match nav.with(|n| (n.zone, n.tab)) {
        (Zone::Bar, _) => vec![("← →", "Cambiar"), ("⏎", "Entrar")],
        (Zone::Content, Tab::Home) => vec![("← →", "Elegir"), ("⌫", "Menú"), ("⏎", "Jugar")],
        (Zone::Content, Tab::Settings) => vec![("⌫", "Menú")],
    };
    view! {
        <footer class="hints" class:tasoller=tasoller
            class:vertical-home=move || nav.with(|n| n.tab == Tab::Home && n.zone == Zone::Content)>
            <span class="device">{move || hid_name.get().unwrap_or_else(|| "Teclado o gamepad".into())}</span>
            <span class="keys">
                {move || if ndx() {
                    view! {
                        <span class="hint"><kbd>"←"</kbd>"Anterior"</span>
                        <span class="hint"><kbd>"→"</kbd>"Siguiente"</span>
                        <span class="hint"><kbd>"↶"</kbd>"Volver"</span>
                        <span class="hint"><kbd>"✓"</kbd>"Confirmar"</span>
                    }.into_any()
                } else if tasoller() {
                    view! {
                        <span class="hint pad-left"><kbd><span class="direction-horizontal">"←"</span><span class="direction-vertical">"↑"</span></kbd><span class="direction-horizontal">"Izquierda"</span><span class="direction-vertical">"Arriba"</span></span>
                        <span class="hint pad-right"><kbd><span class="direction-horizontal">"→"</span><span class="direction-vertical">"↓"</span></kbd><span class="direction-horizontal">"Derecha"</span><span class="direction-vertical">"Abajo"</span></span>
                        <span class="hint pad-back"><kbd>"⌫"</kbd>"Menú"</span>
                        <span class="hint pad-confirm"><kbd>"⏎"</kbd>
                            {move || match nav.with(|n| (n.zone, n.tab)) {
                                (Zone::Content, Tab::Home) => "Jugar",
                                (Zone::Bar, _) => "Entrar",
                                _ => "Confirmar",
                            }}
                        </span>
                    }.into_any()
                } else {
                    hints().into_iter().map(|(k, label)| view! {
                        <span class="hint"><kbd>{if k == "← →" {
                            view! { <span class="direction-horizontal">{k}</span><span class="direction-vertical">"↑ ↓"</span> }.into_any()
                        } else { k.into_any() }}</kbd>{label}</span>
                    }).collect_view().into_any()
                }}
            </span>
        </footer>
    }
}

#[component]
fn TabButton(tab: Tab, label: &'static str, nav: RwSignal<Nav>) -> impl IntoView {
    view! {
        <button
            class="tab"
            tabindex="-1"
            class:current=move || nav.get().tab == tab
            class:focused=move || nav.with(|n| n.tab == tab && n.zone == Zone::Bar)
            on:mousedown=|e| e.prevent_default()
            on:click=move |_| {
                nav.update(|n| { n.tab = tab; n.zone = Zone::Content; });
                input::toolbar_action("back");
            }
        >
            {label}
        </button>
    }
}

fn now() -> (String, String) {
    let opts = |pairs: &[(&str, &str)]| {
        let o = js_sys::Object::new();
        for (k, v) in pairs {
            let _ = js_sys::Reflect::set(&o, &(*k).into(), &(*v).into());
        }
        o
    };
    let d = js_sys::Date::new_0();
    let time = d.to_locale_time_string_with_options("es-CL", &opts(&[("hour", "2-digit"), ("minute", "2-digit"), ("hourCycle", "h23"), ("timeZone", "America/Santiago")]));
    let date = d.to_locale_date_string("es-CL", &opts(&[("weekday", "long"), ("day", "numeric"), ("month", "long"), ("timeZone", "America/Santiago")]));
    (time.into(), date.into())
}

#[component]
fn Clock() -> impl IntoView {
    let t = RwSignal::new(now());
    set_interval(move || t.set(now()), Duration::from_secs(10));
    view! {
        <div class="clock">
            <span class="clock-location">"Santiago de Chile"</span>
            <time class="time">{move || t.get().0}</time>
            <time class="date">{move || t.get().1}</time>
        </div>
    }
}

#[component]
fn Home(games: Memo<Vec<Game>>, nav: RwSignal<Nav>, on_action: Callback<Action>, launching: RwSignal<Option<usize>>) -> impl IntoView {
    // The track slides so the selected cover always sits at screen center.
    let card = Memo::new(move |_| {
        let n = games.with(Vec::len);
        nav.with(|nav| nav.card.min(n.saturating_sub(1)))
    });
    let name = move || games.with(|g| g.get(card.get()).map(|g| g.name.clone()).unwrap_or_default());
    view! {
        <section class="home" class:resting=move || nav.get().zone == Zone::Bar>
            <div class="library-heading">
                <span class="eyebrow">"RYTHM FUN"</span>
                <h1>"Tu próximo ritmo."</h1>
                <p>"Elige un juego y empieza a tocar."</p>
            </div>
            {move || {
                let list = games.get();
                if list.is_empty() {
                    return view! {
                        <p class="empty">"Todavía no hay juegos. Entra a Settings y agrega el primero."</p>
                    }.into_any();
                }
                view! {
                    <div class="carousel">
                    <div class="track" style=move || format!("--i: {}", card.get())>
                        {list.into_iter()
                            .enumerate()
                            .map(|(i, g)| view! { <GameCard i g card nav on_action launching/> })
                            .collect_view()}
                    </div>
                    </div>
                }.into_any()
            }}
            // Re-created on every change so the fade-in replays.
            {move || {
                let n = name();
                view! {
                    <div class="selection-info">
                        <p class="caption">{n}</p>
                    </div>
                }
            }}
        </section>
    }
}

#[component]
fn GameCard(i: usize, g: Game, card: Memo<usize>, nav: RwSignal<Nav>, on_action: Callback<Action>, launching: RwSignal<Option<usize>>) -> impl IntoView {
    let selected = Memo::new(move |_| card.get() == i);
    let initial = g.name.chars().next().unwrap_or('?').to_string();
    view! {
        <button
            class="card"
            tabindex="-1"
            aria-label=g.name.clone()
            class:selected=move || selected.get()
            class:previous=move || card.get().checked_sub(1) == Some(i)
            class:next=move || card.get().checked_add(1) == Some(i)
            style=move || format!("--offset: {}", i as i64 - card.get() as i64)
            class:launching=move || launching.get() == Some(i)
            on:mousedown=|e| e.prevent_default()
            on:click=move |_| {
                nav.update(|n| {
                    n.zone = Zone::Content;
                    n.card = i;
                });
                on_action.run(Action::Confirm);
            }
        >
            {if g.image.is_empty() {
                view! { <div class="art placeholder">{initial}</div> }.into_any()
            } else {
                view! { <img class="art" src=g.image alt="" draggable="false"/> }.into_any()
            }}
        </button>
    }
}

type Draft = RwSignal<Vec<(u32, RwSignal<Game>)>>;

#[component]
fn Settings(
    games: RwSignal<Vec<Game>>,
    loaded: RwSignal<bool>,
    status: RwSignal<Option<(String, bool)>>,
    wallpaper: RwSignal<Option<String>>,
    wallpaper_portrait: RwSignal<Option<String>>,
    wallpaper_landscape: RwSignal<Option<String>>,
    hid_name: RwSignal<Option<String>>,
    hid_raw: RwSignal<String>,
    io4_buttons: RwSignal<Option<[bool; 8]>>,
    controller_status: RwSignal<String>,
    connect_hid: Callback<bool>,
    controllers: Memo<Vec<ControllerBinding>>,
    prefs: RwSignal<Option<backend::Prefs>>,
    save_prefs: Callback<backend::Prefs>,
) -> impl IntoView {
    // Rows are keyed signals so typing re-renders one field, not the whole list (keeps focus).
    let next_id = StoredValue::new(0u32);
    let fresh = move |g: Game| {
        let id = next_id.get_value();
        next_id.set_value(id + 1);
        (id, RwSignal::new(g))
    };
    let draft: Draft = RwSignal::new(games.get_untracked().into_iter().map(fresh).collect());

    let editing = RwSignal::new(None::<u32>);

    // ponytail: writes on every edit; debounce if images make this slow.
    Effect::new(move |prev: Option<()>| {
        let list: Vec<Game> = draft.with(|v| v.iter().map(|(_, g)| g.get()).collect());
        if prev.is_none() || !loaded.get_untracked() {
            return;
        }
        games.set(list.clone());
        spawn_local(async move {
            if let Err(e) = backend::save_games(&list).await {
                status.set(Some((format!("No se pudo guardar: {e}"), true)));
            }
        });
    });

    view! {
        <section class="settings">
            {move || editing.get().and_then(|id| draft.with(|rows| rows.iter().find(|(key, _)| *key == id).map(|(_, g)| *g)))
                .map(|g| view! { <GameEditor g controllers editing/> })}
            <div class="settings-overview" style:display=move || if editing.get().is_some() { "none" } else { "block" }>
            <div class="game-list-heading"><h2>"Juegos"</h2><span>"Los cambios se guardan automáticamente"</span></div>
            <For each=move || draft.get() key=|(id, _)| *id let((id, g))>
                <GameRow id g draft editing/>
            </For>
            <div class="actions">
                <button on:click=move |_| {
                    let entry = fresh(Game::default());
                    draft.update(|v| v.push(entry));
                    editing.set(Some(entry.0));
                }>"Agregar juego"</button>
            </div>

            <h2>"Tarjetas (Aime)"</h2>
            <CardManager status/>

            <h2>"Sistema"</h2>
            <SystemPrefs prefs save_prefs/>
            <DisplayRecovery/>
            <crate::remote_control::RemoteControlSettings/>

            <h2>"Fondo de pantalla"</h2>
            <p>"El fondo cambia automáticamente según la orientación de la ventana. Usa una imagen 9:16 para vertical y 16:9 para horizontal; se recortan al centro para llenar la pantalla."</p>
            <Wallpaper wallpaper=wallpaper_portrait status orientation="portrait" label="Vertical"/>
            <Wallpaper wallpaper=wallpaper_landscape status orientation="landscape" label="Horizontal"/>
            <Wallpaper wallpaper status label="Fondo de respaldo"/>
            <p>"El fondo de respaldo se usa cuando no hay una imagen para la orientación actual."</p>

            <h2>"Controlador"</h2>
            <p>{move || hid_name.get().unwrap_or_else(|| "Teclado o gamepad".into())}</p>
            <p>{controller_status}</p>
            <p>"NoronDX IO4: un botón por acción: ← anterior · → siguiente · ✓ confirmar · ↶ volver. Los otros cuatro quedan sin asignación en el launcher. Suelta los botones entre acciones."</p>
            <p>"En Settings: anterior/siguiente recorren los controles; confirmar los activa. En un ajuste numérico, confirma para editar y vuelve a confirmar o usa volver para terminar."</p>
            <div class="io4-diagnostic" aria-label="Botones del aro NoronDX">
                {(0..8).map(move |i| view! {
                    <span class:pressed=move || io4_buttons.get().is_some_and(|b| b[i])
                        aria-label=move || format!("Botón {}: {}", i + 1, if io4_buttons.get().is_some_and(|b| b[i]) { "pulsado" } else { "suelto" })>{i + 1}</span>
                }).collect_view()}
            </div>
            <p>"TASOLLER PLUS: izquierda (amarillo) | derecha (naranja) | volver (morado) | confirmar (rosa), de izquierda a derecha y en ambas filas. Los LED aumentan de brillo al tocar. Una acción por toque. Durante el juego, FN1 + FN2 simultáneos lo cierran y vuelven al launcher."</p>
            <button on:click=move |_| connect_hid.run(true)>"Conectar controlador"</button>
            <pre class="raw">{hid_raw}</pre>
            </div>
        </section>
    }
}

#[component]
fn GameRow(id: u32, g: RwSignal<Game>, draft: Draft, editing: RwSignal<Option<u32>>) -> impl IntoView {
    let shift = move |d: isize| {
        draft.update(|v| {
            let Some(i) = v.iter().position(|(k, _)| *k == id) else { return };
            let j = i as isize + d;
            if (0..v.len() as isize).contains(&j) {
                v.swap(i, j as usize);
            }
        })
    };
    view! {
        <article class="game-summary">
            <div class="game-summary-art" aria-hidden="true">
                {move || g.with(|game| if game.image.is_empty() { view! { <span>"♪"</span> }.into_any() }
                    else { view! { <img src=game.image.clone() alt=""/> }.into_any() })}
            </div>
            <div class="game-summary-copy">
                <strong>{move || g.with(|game| if game.name.is_empty() { "Juego sin nombre".into() } else { game.name.clone() })}</strong>
                <span title=move || g.with(|game| game.path.clone())>{move || g.with(|game| if game.path.is_empty() { "Elige un ejecutable para comenzar".into() } else { game.path.clone() })}</span>
            </div>
            <div class="game-summary-actions">
                <button id=format!("configure-game-{id}") class="configure-game" on:click=move |_| editing.set(Some(id))>"Configurar"</button>
                <button title="Subir" aria-label="Subir juego" disabled=move || draft.with(|v| v.first().is_some_and(|(k, _)| *k == id)) on:click=move |_| shift(-1)>"↑"</button>
                <button title="Bajar" aria-label="Bajar juego" disabled=move || draft.with(|v| v.last().is_some_and(|(k, _)| *k == id)) on:click=move |_| shift(1)>"↓"</button>
                <button title="Quitar" aria-label="Quitar juego" on:click=move |_| draft.update(|v| v.retain(|(k, _)| *k != id))>"✕"</button>
            </div>
        </article>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GameSection { General, Display, Sound, Controller, Advanced }

#[component]
fn GameEditor(g: RwSignal<Game>, controllers: Memo<Vec<ControllerBinding>>, editing: RwSignal<Option<u32>>) -> impl IntoView {
    let section = RwSignal::new(GameSection::General);
    let return_id = editing.get_untracked().unwrap_or_default();
    Effect::new(move |_| {
        set_timeout(move || {
            if let Some(button) = document().get_element_by_id("game-editor-back").and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
                let _ = button.focus();
                button.scroll_into_view();
            }
        }, Duration::from_millis(0));
    });
    view! {
        <div class="game-editor">
            <button id="game-editor-back" class="game-editor-back" on:click=move |_| {
                editing.set(None);
                set_timeout(move || {
                    if let Some(button) = document().get_element_by_id(&format!("configure-game-{return_id}")).and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) { let _ = button.focus(); }
                }, Duration::from_millis(0));
            }>"← Volver a juegos"</button>
            <header class="game-editor-heading"><p>"CONFIGURACIÓN DEL JUEGO"</p>
                <h2>{move || g.with(|game| if game.name.is_empty() { "Juego sin nombre".into() } else { game.name.clone() })}</h2>
                <span>"Los cambios se guardan automáticamente"</span>
            </header>
            <nav class="game-editor-sections" aria-label="Secciones del juego">
                {[(GameSection::General, "General"), (GameSection::Display, "Pantalla"), (GameSection::Sound, "Sonido"), (GameSection::Controller, "Controlador"), (GameSection::Advanced, "Avanzado")].into_iter().map(move |(value, label)| view! {
                    <button class:active=move || section.get() == value aria-pressed=move || section.get() == value on:click=move |_| section.set(value)>{label}</button>
                }).collect_view()}
            </nav>
            <GameOptions g controllers section/>
        </div>
    }
}

/// Per-game extras: scripts, card file and display mode. Empty / 0 = not used.
#[component]
fn GameOptions(g: RwSignal<Game>, controllers: Memo<Vec<ControllerBinding>>, section: RwSignal<GameSection>) -> impl IntoView {
    let on_image = move |e: leptos::ev::Event| {
        let input: HtmlInputElement = event_target(&e);
        if let Some(file) = input.files().and_then(|l| l.get(0)) {
            spawn_local(async move {
                if let Ok(url) = backend::read_as_data_url(file).await {
                    g.update(|g| g.image = url);
                }
            });
        }
    };
    let browse = move |_| {
        spawn_local(async move {
            if let Some(p) = backend::pick_game_path().await {
                g.update(|g| g.path = p);
            }
        })
    };

    let choices = Memo::new(move |_| {
        let mut list = vec![
            ControllerBinding { id: "hid:0e8f:1231".into(), name: "TASOLLER PLUS".into() },
            ControllerBinding { id: "hid:0ca3:0021".into(), name: "NoronDX IO4".into() },
        ];
        for binding in controllers.get().into_iter().chain(g.with(|g| g.controller.clone())) {
            if !list.iter().any(|c| c.id == binding.id) { list.push(binding); }
        }
        list
    });
    let text = move |label: &'static str, hint: &'static str, get: fn(&Game) -> &String, set: fn(&mut Game, String)| {
        view! {
            <label>
                <span>{label}</span>
                <input
                    placeholder=hint
                    prop:value=move || g.with(|g| get(g).clone())
                    on:input=move |e| g.update(|g| set(g, event_target_value(&e)))
                />
            </label>
        }
    };
    let num = move |label: &'static str, get: fn(&Display) -> u32, set: fn(&mut Display, u32)| {
        view! {
            <label>
                <span>{label}</span>
                <input
                    type="number"
                    min="0"
                    placeholder="actual"
                    prop:value=move || g.with(|g| match get(&g.display) { 0 => String::new(), n => n.to_string() })
                    on:input=move |e| g.update(|g| set(&mut g.display, event_target_value(&e).parse().unwrap_or(0)))
                />
            </label>
        }
    };
    view! {
        <div class="options game-editor-panel">
            <section style:display=move || if section.get() == GameSection::General { "block" } else { "none" }>
                <h3>"General"</h3>
                <div class="game-general-art">
                    <label class="thumb" title="Elegir imagen">
                        {move || g.with(|game| (!game.image.is_empty()).then(|| view! { <img src=game.image.clone() alt="Portada del juego"/> }))}
                        <input id="game-art-input" type="file" accept="image/*" on:change=on_image/>
                    </label>
                    <div><strong>"Portada del juego"</strong><p class="note">"Elige una imagen para reconocerlo en Home."</p>
                        <button on:click=move |_| { if let Some(input) = document().get_element_by_id("game-art-input").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { input.click(); } }>"Elegir imagen…"</button>
                    </div>
                </div>
                <div class="grid">
                    {text("Nombre", "Nombre del juego", |g| &g.name, |g, v| g.name = v)}
                    {text("Ejecutable o acceso directo", r"C:\juegos\juego.bat", |g| &g.path, |g, v| g.path = v)}
                </div>
                {backend::is_tauri().then(|| view! { <button class="game-browse" on:click=browse>"Examinar ejecutable…"</button> })}
            </section>
            <section style:display=move || if section.get() == GameSection::Sound { "block" } else { "none" }>
                <h3>"Sonido"</h3>
                <p>"Ajusta el volumen base del juego como porcentaje de amplitud del volumen de Windows al iniciar."</p>
                <label class="game-volume"><span>"Volumen base"</span>
                    <div class="game-volume-input"><input type="number" min="0" max="100" step="1" aria-label="Volumen base en porcentaje"
                        prop:value=move || g.with(|game| crate::game_audio::effective_audio(game.audio, &game.name, &game.path).base_percent.to_string())
                        on:input=move |e| { if let Ok(value) = event_target_value(&e).parse::<i32>() { g.update(|game| game.audio = Some(crate::game_audio::AudioSettings { base_percent: value.clamp(0, 100) as u8 })); } }/>
                    <span>"%"</span></div>
                </label>
                <button on:click=move |_| g.update(|game| game.audio = None)>"Restablecer valor predeterminado"</button>
                <p class="note">{move || g.with(|game| format!("Predeterminado para este juego: {}%.", crate::game_audio::effective_audio(None, &game.name, &game.path).base_percent))}</p>
                <p class="game-audio-note">"Se aplica al próximo inicio y afecta temporalmente a toda la salida de audio. Al cerrar el juego, se restaura el volumen anterior. Los controles de auriculares del juego siguen funcionando."</p>
            </section>
            <section style:display=move || if section.get() == GameSection::Controller { "block" } else { "none" }>
                <h3>"Controlador"</h3>
            <label class="controller-choice">
                <span>"Control asociado"</span>
                <select
                    prop:value=move || g.with(|g| g.controller.as_ref().map(|c| c.id.clone()).unwrap_or_default())
                    on:change=move |e| {
                        let selected = event_target_value(&e);
                        g.update(|g| g.controller = choices.get_untracked().into_iter().find(|c| c.id == selected));
                    }
                >
                    <option value="">"Sin asociación"</option>
                    {move || choices.get().into_iter().map(|c| view! { <option value=c.id>{c.name}</option> }).collect_view()}
                </select>
            </label>
            <p class="note">"Al conectar este control, el juego aparece primero en Home. Abrir otro juego pedirá confirmación."</p>
            </section>
            <section style:display=move || if section.get() == GameSection::Advanced { "block" } else { "none" }>
            <h3>"Avanzado"</h3>
            {move || g.with(|game| {
                let name = game.name.to_ascii_lowercase();
                let path = game.path.to_ascii_lowercase();
                (name.contains("maimai") || path.contains("maimai") || path.contains("sinmai"))
                    .then(|| view! { <MajdataTool g/> <crate::maimai::MaimaiTool g/> })
            })}
            <div class="grid">
                {text("Script antes", r"C:\juegos\antes.bat", |g| &g.pre, |g, v| g.pre = v)}
                {text("Script después", r"C:\juegos\despues.bat", |g| &g.post, |g, v| g.post = v)}
                {text("Archivo de tarjeta", r"DEVICE\aime.txt (relativo al juego)", |g| &g.aime_path, |g, v| g.aime_path = v)}
            </div>
            </section>
            <section style:display=move || if section.get() == GameSection::Display { "block" } else { "none" }>
            <h3>"Pantalla"</h3>
            <p class="note">"Pantalla principal mientras se juega. Vacío = no cambiar. Resolución en horizontal (ej. 1920×1080); la rotación la gira."</p>
            <div class="grid display">
                {num("Ancho", |d| d.width, |d, v| d.width = v)}
                {num("Alto", |d| d.height, |d, v| d.height = v)}
                {num("Hz", |d| d.hz, |d, v| d.hz = v)}
                <label>
                    <span>"Orientación"</span>
                    <select on:change=move |e| g.update(|g| g.display.rotation = event_target_value(&e).parse().ok())>
                        {[(None, "No cambiar"), (Some(0), "0° horizontal"), (Some(90), "90° vertical"), (Some(180), "180° horizontal invertida"), (Some(270), "270° vertical invertida")]
                            .into_iter()
                            .map(|(r, label)| view! {
                                <option
                                    value=r.map(|r: u32| r.to_string()).unwrap_or_default()
                                    selected=move || g.with(|g| g.display.rotation == r)
                                >{label}</option>
                            })
                            .collect_view()}
                    </select>
                </label>
            </div>
            </section>
        </div>
    }
}

#[component]
fn MajdataTool(g: RwSignal<Game>) -> impl IntoView {
    let inventory = RwSignal::new(None::<backend::MajdataInventory>);
    let message = RwSignal::new(None::<(String, bool)>);
    let busy = RwSignal::new(false);
    let busy_label = RwSignal::new(String::new());
    let output_details = RwSignal::new(None::<(String, String)>);

    let refresh = move |_| {
        if busy.get_untracked() { return; }
        busy.set(true);
        busy_label.set("Leyendo lista…".into());
        message.set(Some(("Leyendo charts de C001…".into(), false)));
        let path = g.with_untracked(|game| game.path.clone());
        spawn_local(async move {
            match backend::majdata_inventory(&path).await {
                Ok(found) => {
                    let total = found.songs.len();
                    let bad_xml = found.warnings.len();
                    inventory.set(Some(found));
                    message.set(Some((format!("{total} canciones instaladas{}.",
                        if bad_xml > 0 { format!(" · {bad_xml} Music.xml no se pudieron leer") } else { String::new() }), false)));
                }
                Err(error) => message.set(Some((error, true))),
            }
            busy.set(false);
            busy_label.set(String::new());
        });
    };

    let import = move |_| {
        if busy.get_untracked() { return; }
        busy.set(true);
        busy_label.set("Importando…".into());
        message.set(Some(("Importando ZIP de majdata… No cierres el launcher.".into(), false)));
        let path = g.with_untracked(|game| game.path.clone());
        spawn_local(async move {
            match backend::import_majdata(&path).await {
                Ok(result) => {
                    let (output, is_error) = backend::summarize_majdata_import(result.exit_code, &result.stdout, &result.stderr);
                    let report = result.report_path.as_ref().map(|path| format!("\nInforme: {path}")).unwrap_or_default();
                    output_details.set(Some((result.stdout, result.stderr)));
                    message.set(Some((format!("{output}{report}"), is_error)));
                    if result.exit_code <= 1 {
                        match backend::majdata_inventory(&path).await {
                            Ok(found) => inventory.set(Some(found)),
                            Err(error) => message.update(|value| {
                                if let Some((text, _)) = value {
                                    text.push_str(&format!("\nNo se pudo actualizar la lista: {error}"));
                                }
                            }),
                        }
                    }
                }
                Err(error) => message.set(Some((error, true))),
            }
            busy.set(false);
            busy_label.set(String::new());
        });
    };

    view! {
        <details class="majdata-tool">
            <summary>"Charts de maimai (majdata)"</summary>
            <p>"Con el juego cerrado, copia los ZIP directamente en "<code>"Package\\majdata"</code>" y pulsa Importar. Se instalarán en "<code>"Package\\options\\C001"</code>". No extraigas los ZIP."</p>
            <p class="note">"Los ZIP deben incluir maidata.txt y track.mp3, .wav o .ogg; bg.jpg/png/jpeg es opcional. El importador local usa Python y MaiChartManager de Modding-tools. Si la ruta del juego es un acceso directo, elige la carpeta Package cuando se solicite. Las portadas (512×512) y miniaturas (128×128) se preparan automáticamente al próximo inicio del juego y quedan guardadas en caché."</p>
            {backend::is_tauri().then(|| view! {
                <div class="actions">
                    <button prop:disabled=move || busy.get() on:click=import>
                        {move || if busy.get() { busy_label.get() } else { "Importar majdata".into() }}
                    </button>
                    <button prop:disabled=move || busy.get() on:click=refresh>"Ver canciones / actualizar lista"</button>
                </div>
            })}
            {move || message.get().map(|(text, error)| view! {
                <p class="note" class:error=error role="status" style="white-space: pre-wrap">{text}</p>
            })}
            {move || inventory.get().map(|found| view! {
                <ul class="majdata-songs" style="max-height: 12rem; overflow-y: auto;">
                    {found.songs.into_iter().map(|song| {
                        let difficulties = song.difficulties.join(" · ");
                        view! { <li><strong>{song.title}</strong>" · "{song.id}" · "{difficulties}</li> }
                    }).collect_view()}
                </ul>
                {(!found.warnings.is_empty()).then(|| view! {
                    <details>
                        <summary>{format!("{} Music.xml con problemas", found.warnings.len())}</summary>
                        <ul>{found.warnings.into_iter().map(|warning| view! { <li>{warning}</li> }).collect_view()}</ul>
                    </details>
                })}
            })}
            {move || output_details.get().map(|(stdout, stderr)| {
                (!stdout.is_empty() || !stderr.is_empty()).then(|| view! {
                    <details>
                        <summary>"Detalles de importación"</summary>
                        <pre class="raw">{format!("{}{}", stdout, if stderr.is_empty() { String::new() } else { format!("\n{stderr}") })}</pre>
                    </details>
                })
            }).flatten()}
        </details>
    }
}

#[component]
fn DisplayRecovery() -> impl IntoView {
    let busy = RwSignal::new(false);
    let result = RwSignal::new(None::<(String, bool)>);
    view! {
        <h3>"Recuperación de pantalla"</h3>
        <p>"Si ya no tienes el monitor anterior, puedes omitir su restauración pendiente. Se conservará una copia del respaldo y el próximo juego guardará la configuración del monitor actual para restaurarla al salir."</p>
        <button disabled=move || busy.get() on:click=move |_| {
            if busy.get_untracked() { return; }
            busy.set(true);
            result.set(None);
            spawn_local(async move {
                let message = match backend::override_display_recovery().await {
                    Ok(Some(path)) => (format!("Recuperación omitida. Ya puedes abrir el juego usando el monitor actual. Respaldo anterior: {path}"), false),
                    Ok(None) => ("No hay una restauración de pantalla pendiente. Ya puedes usar el monitor actual.".into(), false),
                    Err(error) => (error, true),
                };
                result.set(Some(message));
                busy.set(false);
            });
        }>{move || if busy.get() { "Archivando respaldo…" } else { "Usar monitor actual" }}</button>
        <p role="status" aria-live="polite" class:err=move || result.with(|r| r.as_ref().is_some_and(|(_, error)| *error))>
            {move || result.get().map(|(text, _)| text)}
        </p>
    }
}

#[component]
fn SystemPrefs(prefs: RwSignal<Option<backend::Prefs>>, save_prefs: Callback<backend::Prefs>) -> impl IntoView {
    let toggle = move |label: &'static str, get: fn(&backend::Prefs) -> bool, set: fn(&mut backend::Prefs, bool)| {
        view! {
            <label class="switch">
                <input
                    type="checkbox"
                    prop:checked=move || prefs.with(|p| p.as_ref().is_some_and(get))
                    prop:disabled=move || prefs.with(Option::is_none)
                    on:change=move |e| {
                        let Some(mut p) = prefs.get_untracked() else { return };
                        set(&mut p, event_target_checked(&e));
                        save_prefs.run(p);
                    }
                />
                {label}
            </label>
        }
    };
    view! {
        <div class="prefs">
            <crate::sonos::SonosSettings/>
            <p class="weather-credit">"Clima de Santiago: "<a href="https://open-meteo.com/" target="_blank" rel="noopener noreferrer" on:click=move |e| {
                if backend::is_tauri() { e.prevent_default(); spawn_local(async { let _ = backend::open_weather_source().await; }); }
            }>"Open-Meteo"</a></p>
            {toggle("Iniciar con Windows", |p| p.autostart, |p, v| p.autostart = v)}
            {toggle("Siempre encima (excepto mientras se juega)", |p| p.always_on_top, |p, v| p.always_on_top = v)}
            {toggle("Pantalla completa (F11 para alternar)", |p| p.fullscreen, |p, v| p.fullscreen = v)}
            <label class="cabinet-mode">"Encuadre de pantalla"
                <select aria-label="Encuadre de pantalla" prop:value=move || prefs.with(|p| p.map(|p| if p.noron_display.automatic { "auto" } else if p.noron_display.enabled { "noron" } else { "normal" }).unwrap_or("auto"))
                    on:change=move |e| {
                        if let Some(mut p) = prefs.get_untracked() {
                            let mode = event_target_value(&e);
                            p.noron_display.automatic = mode == "auto";
                            p.noron_display.enabled = mode == "noron";
                            save_prefs.run(p);
                        }
                    }>
                    <option value="auto">"Automático: NDX → encuadre y pantalla completa"</option>
                    <option value="normal">"Normal"</option>
                    <option value="noron">"NoronDX / SDEZ"</option>
                </select>
            </label>
            <fieldset class="noron-calibration">
                <legend>"Pantalla NoronDX"</legend>
                <p>"El encuadre parte de SDEZ y mantiene fijo el centro al cambiar el tamaño. Usa la guía para alinearlo con la abertura interior del control. F8 alterna entre normal y NoronDX."</p>
                {toggle("Mostrar guía de alineación", |p| p.noron_display.calibration_guide, |p, v| p.noron_display.calibration_guide = v)}
                <label>"Tamaño del círculo"
                    <input type="range" min="50" max="100" step="1" aria-label="Tamaño del círculo NoronDX"
                        prop:value=move || prefs.with(|p| p.map(|p| p.noron_display.normalized().scale * 100.0).unwrap_or(100.0))
                        on:input=move |e| {
                            if let (Some(mut p), Ok(value)) = (prefs.get_untracked(), event_target_value(&e).parse::<f64>()) {
                                p.noron_display.scale = value / 100.0;
                                save_prefs.run(p);
                            }
                        }/>
                </label>
                <label>"Centrado horizontal"
                    <input type="range" min="-160" max="160" step="1" aria-label="Centrado horizontal NoronDX"
                        prop:value=move || prefs.with(|p| p.map(|p| p.noron_display.normalized().offset_x).unwrap_or(0.0))
                        on:input=move |e| {
                            if let (Some(mut p), Ok(value)) = (prefs.get_untracked(), event_target_value(&e).parse::<f64>()) {
                                p.noron_display.offset_x = value;
                                save_prefs.run(p);
                            }
                        }/>
                </label>
                <label>"Posición vertical: arriba → abajo"
                    <input type="range" min="0" max="100" step="1" aria-label="Posición vertical NoronDX"
                        prop:value=move || prefs.with(|p| p.map(|p| p.noron_display.normalized().position * 100.0).unwrap_or(100.0))
                        on:input=move |e| {
                            if let (Some(mut p), Ok(value)) = (prefs.get_untracked(), event_target_value(&e).parse::<f64>()) {
                                p.noron_display.position = value / 100.0;
                                save_prefs.run(p);
                            }
                        }/>
                </label>
                <button on:click=move |_| {
                    if let Some(mut p) = prefs.get_untracked() {
                        p.noron_display.scale = 1.0;
                        p.noron_display.position = 1.0;
                        p.noron_display.offset_x = 0.0;
                        save_prefs.run(p);
                    }
                }>"Restablecer encuadre de SDEZ"</button>
            </fieldset>
        </div>
    }
}

/// Virtual Aime cards. The active one is written to each game's card file right before it starts.
#[component]
fn CardManager(status: RwSignal<Option<(String, bool)>>) -> impl IntoView {
    let rows = RwSignal::new(Vec::<RwSignal<Card>>::new());
    let active = RwSignal::new(String::new());
    // Autosave stays off until the file loaded, so a failed read cannot wipe it.
    let loaded = RwSignal::new(false);
    spawn_local(async move {
        match backend::load_cards().await {
            Ok(c) => {
                active.set(c.active);
                rows.set(c.cards.into_iter().map(RwSignal::new).collect());
                loaded.set(true);
            }
            Err(e) => status.set(Some((format!("No se pudieron cargar las tarjetas: {e}"), true))),
        }
    });
    Effect::new(move |_| {
        if !loaded.get() {
            return;
        }
        let cards = Cards { active: active.get(), cards: rows.with(|v| v.iter().map(|c| c.get()).collect()) };
        spawn_local(async move {
            if let Err(e) = backend::save_cards(&cards).await {
                status.set(Some((format!("No se pudieron guardar las tarjetas: {e}"), true)));
            }
        });
    });
    let add = move |_| {
        let card = Card::random(format!("Tarjeta {}", rows.with(Vec::len) + 1));
        if active.with(String::is_empty) {
            active.set(card.id.clone());
        }
        rows.update(|v| v.push(RwSignal::new(card)));
    };

    view! {
        <For each=move || rows.get() key=|c| c.get_untracked().id let(c)>
            {
                let id = c.get_untracked().id;
                let id_active = id.clone();
                let id_remove = id.clone();
                view! {
                    <div class="row card-row" class:active=move || active.with(|a| *a == id)>
                        <input
                            type="radio"
                            name="active-card"
                            title="Usar esta tarjeta"
                            prop:checked={let id = id_active.clone(); move || active.with(|a| *a == id)}
                            on:change=move |_| active.set(id_active.clone())
                        />
                        <input
                            placeholder="Nombre"
                            prop:value=move || c.with(|c| c.name.clone())
                            on:input=move |e| c.update(|c| c.name = event_target_value(&e))
                        />
                        <input
                            class="path number"
                            class:invalid=move || !c.with(Card::is_valid)
                            inputmode="numeric"
                            maxlength="20"
                            placeholder="20 dígitos"
                            prop:value=move || c.with(|c| c.number.clone())
                            on:input=move |e| c.update(|c| c.number = event_target_value(&e).chars().filter(char::is_ascii_digit).collect())
                        />
                        <button title="Quitar" on:click=move |_| {
                            rows.update(|v| v.retain(|r| r.get_untracked().id != id_remove));
                            if active.get_untracked() == id_remove {
                                active.set(rows.with_untracked(|v| v.first().map(|r| r.get_untracked().id).unwrap_or_default()));
                            }
                        }>"✕"</button>
                    </div>
                }
            }
        </For>
        <div class="actions">
            <button on:click=add>"Agregar tarjeta"</button>
        </div>
    }
}

#[component]
fn Wallpaper(
    wallpaper: RwSignal<Option<String>>,
    status: RwSignal<Option<(String, bool)>>,
    label: &'static str,
    #[prop(optional)] orientation: Option<&'static str>,
) -> impl IntoView {
    let set = move |w: Option<String>| {
        spawn_local(async move {
            match backend::save_wallpaper(w.as_deref(), orientation).await {
                Ok(()) => wallpaper.set(w),
                Err(e) => status.set(Some((format!("No se pudo guardar el fondo: {e}"), true))),
            }
        })
    };
    let on_pick = move |e: leptos::ev::Event| {
        let input: HtmlInputElement = event_target(&e);
        if let Some(file) = input.files().and_then(|l| l.get(0)) {
            spawn_local(async move {
                match backend::read_as_data_url(file).await {
                    Ok(url) => set(Some(url)),
                    Err(e) => status.set(Some((format!("No se pudo leer la imagen: {e}"), true))),
                }
            });
        }
    };
    view! {
        <div class="wallpaper-setting">
        <h3>{label}</h3>
        <div class="wallpaper-row">
            <div
                class="wallpaper-preview"
                class:portrait=orientation == Some("portrait")
                style=move || wallpaper.get().map(|w| format!("background-image: url(\"{w}\")")).unwrap_or_default()
            ></div>
            <label class="button">
                "Elegir imagen"
                <input type="file" accept="image/*" aria-label=format!("Elegir imagen: {label}") on:change=on_pick/>
            </label>
            {move || wallpaper.with(Option::is_some).then(|| view! {
                <button on:click=move |_| set(None)>"Quitar fondo"</button>
            })}
        </div>
        </div>
    }
}
