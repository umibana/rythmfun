use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, time::Duration};

#[derive(Clone, Default, Deserialize)]
pub struct Room { pub id: String, pub name: String }
#[derive(Clone, Default, Deserialize)]
pub struct Playback {
    pub title: String, pub artist: String, pub album: String, pub art: String,
    pub state: String, pub can_pause: bool, pub can_play: bool, pub can_next: bool, pub can_previous: bool,
    pub volume: Option<u8>, pub muted: Option<bool>,
}
#[derive(Clone, Default, Deserialize)]
pub struct Snapshot { pub rooms: Vec<Room>, pub selected: String, pub playback: Playback, pub message: String }

#[derive(Clone, Copy)]
pub struct Model {
    pub data: RwSignal<Snapshot>, pub error: RwSignal<String>, pub busy: RwSignal<bool>,
    pub controlling: RwSignal<bool>,
    pub preferred: RwSignal<String>, pub seed: RwSignal<String>, pub refresh: Callback<bool>,
    pub control: Callback<&'static str>,
}
fn saved(key: &str) -> String {
    web_sys::window().and_then(|w| w.local_storage().ok().flatten()).and_then(|s| s.get_item(key).ok().flatten()).unwrap_or_default()
}
fn save(key: &str, value: &str) {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) { let _ = s.set_item(key, value); }
}
pub fn init(enabled: Memo<bool>) {
    let data = RwSignal::new(Snapshot::default());
    let error = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let controlling = RwSignal::new(false);
    let preferred = RwSignal::new(saved("sonos-room"));
    let seed = RwSignal::new(saved("sonos-seed"));
    let alive = Arc::new(AtomicBool::new(true));
    let active = alive.clone();
    let refresh = Callback::new(move |force: bool| {
        if busy.get_untracked() || controlling.get_untracked() { return; }
        busy.set(true);
        let room = preferred.get_untracked(); let address = seed.get_untracked();
        let active = active.clone();
        spawn_local(async move {
            let result = crate::backend::sonos_snapshot(&room, &address, force).await;
            if !active.load(Ordering::Relaxed) { return; }
            busy.set(false);
            if room != preferred.get_untracked() || address != seed.get_untracked() { return; }
            match result {
                Ok(value) => { data.set(value); error.set(String::new()); },
                Err(message) => { data.set(Snapshot::default()); error.set(message); },
            }
        });
    });
    let active = alive.clone();
    let control = Callback::new(move |action: &'static str| {
        if controlling.get_untracked() { return; }
        let room = data.get_untracked().selected;
        if room.is_empty() { return; }
        controlling.set(true);
        let active = active.clone();
        spawn_local(async move {
            let result = crate::backend::sonos_control(&room, action).await;
            if !active.load(Ordering::Relaxed) { return; }
            controlling.set(false);
            match result { Ok(()) => refresh.run(false), Err(e) => error.set(e) }
        });
    });
    provide_context(Model { data, error, busy, controlling, preferred, seed, refresh, control });
    Effect::new(move |_| { if enabled.get() { refresh.run(false); } });
    let timer = set_interval_with_handle(move || { if enabled.get_untracked() { refresh.run(false); } }, Duration::from_secs(5)).ok();
    on_cleanup(move || { alive.store(false, Ordering::Relaxed); if let Some(timer) = timer { timer.clear(); } });
}

#[component]
pub fn Sonos(playing: RwSignal<bool>) -> impl IntoView {
    let m = expect_context::<Model>();
    view! {
        <section class="sonos-widget" aria-label="Música en Sonos" class:is-playing=move || m.data.with(|d| d.playback.state == "PLAYING")>
            <div class="sonos-art">
                <span aria-hidden="true">"♫"</span>
                {move || { let art = m.data.get().playback.art; (!art.is_empty()).then(|| view! { <img src=art alt="Carátula del álbum" referrerpolicy="no-referrer" on:error=move |_| m.data.update(|d| d.playback.art.clear())/> }) }}
            </div>
            <div class="sonos-info" aria-live="polite">
                <span class="sonos-eyebrow">{move || m.data.with(|d| d.rooms.iter().find(|r| r.id == d.selected).map(|r| format!("SONOS · {}", r.name)).unwrap_or_else(|| "SONOS".into()))}</span>
                <strong class="sonos-title">{move || m.data.with(|d| if !d.playback.title.is_empty() { d.playback.title.clone() } else if d.playback.state == "PLAYING" { "Reproduciendo en Sonos".into() } else { "Tu música, aquí".into() })}</strong>
                <span class="sonos-artist">{move || m.data.with(|d| if !d.playback.artist.is_empty() { d.playback.artist.clone() } else if !d.message.is_empty() { d.message.clone() } else { "Envía música desde tu teléfono".into() })}</span>
                <small class="sonos-album">{move || m.data.get().playback.album}</small>
                <div class="sonos-bottom">
                    <div class="sonos-bars" role="img" aria-label="Animación de reproducción; no representa el espectro del audio" title="Animación decorativa de reproducción">
                        {(0..12).map(|i| view! { <i style=format!("--bar:{};--delay:-{}ms", [35,65,45,90,55,75,100,60,85,40,70,50][i], i*173)></i> }).collect_view()}
                    </div>
                    <div class="sonos-controls">
                        <button aria-label="Canción anterior" aria-busy=move || m.controlling.get().to_string() disabled=move || playing.get() || !m.data.get().playback.can_previous on:click=move |_| m.control.run("Previous")>"⏮"</button>
                        <button aria-label=move || if m.data.with(|d| d.playback.state == "PLAYING") { "Pausar música" } else { "Reanudar música" }
                            aria-busy=move || m.controlling.get().to_string()
                            disabled=move || playing.get() || m.data.with(|d| if d.playback.state == "PLAYING" { !d.playback.can_pause } else { !d.playback.can_play })
                            on:click=move |_| m.control.run(if m.data.with(|d| d.playback.state == "PLAYING") { "Pause" } else { "Play" })>
                            {move || if m.data.with(|d| d.playback.state == "PLAYING") { "Ⅱ" } else { "▶" }}
                        </button>
                        <button aria-label="Siguiente canción" aria-busy=move || m.controlling.get().to_string() disabled=move || playing.get() || !m.data.get().playback.can_next on:click=move |_| m.control.run("Next")>"⏭"</button>
                        <button aria-label="Bajar volumen" aria-busy=move || m.controlling.get().to_string() disabled=move || playing.get() || !m.data.get().playback.volume.is_some_and(|v| v > 0) on:click=move |_| m.control.run("VolumeDown")>"−"</button>
                        <span class="sonos-volume" aria-label="Volumen del grupo Sonos">{move || m.data.get().playback.volume.map(|v| format!("{v}%")).unwrap_or_else(|| "—".into())}</span>
                        <button aria-label="Subir volumen" aria-busy=move || m.controlling.get().to_string() disabled=move || playing.get() || !m.data.get().playback.volume.is_some_and(|v| v < 100) on:click=move |_| m.control.run("VolumeUp")>"+"</button>
                        <button aria-label=move || if m.data.get().playback.muted == Some(true) { "Quitar mute" } else { "Silenciar música" }
                            aria-pressed=move || (m.data.get().playback.muted == Some(true)).to_string() aria-busy=move || m.controlling.get().to_string()
                            disabled=move || playing.get() || m.data.get().playback.muted.is_none() on:click=move |_| m.control.run("ToggleMute")>
                            {move || if m.data.get().playback.muted == Some(true) { "🔇" } else { "🔊" }}
                        </button>
                    </div>
                </div>
                <small class="sonos-error" role="status">{move || m.error.get()}</small>
            </div>
        </section>
    }
}

#[component]
pub fn SonosSettings() -> impl IntoView {
    let m = expect_context::<Model>();
    let draft = RwSignal::new(m.seed.get_untracked());
    view! {
        <fieldset class="sonos-settings">
            <legend>"Música · Sonos"</legend>
            <p>"Muestra lo que suena en tus Sonos, incluido AirPlay. Controla la música desde tu teléfono. El PC y los altavoces deben estar en la misma red local."</p>
            <label>"Habitación o grupo"
                <select disabled=move || m.busy.get() prop:value=move || m.preferred.get() on:change=move |e| {
                    let value = event_target_value(&e); save("sonos-room", &value); m.preferred.set(value); m.data.update(|d| { d.selected.clear(); d.playback = Playback::default(); }); m.refresh.run(false);
                }>
                    <option value="" selected=move || m.preferred.get().is_empty()>"Automático · grupo que está reproduciendo"</option>
                    <For each=move || m.data.get().rooms key=|r| (r.id.clone(), r.name.clone()) children=move |r| {
                        let id = r.id.clone();
                        view! { <option value=r.id selected=move || m.preferred.get() == id>{r.name}</option> }
                    }/>
                </select>
            </label>
            <label>"IP de un Sonos (opcional)"
                <input placeholder="192.168.8.20" prop:value=move || draft.get() on:input=move |e| draft.set(event_target_value(&e))/>
            </label>
            <button disabled=move || m.busy.get() on:click=move |_| {
                let value = draft.get_untracked().trim().to_owned();
                let valid = value.is_empty() || value.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_private());
                if !valid { m.error.set("Escribe una IP local válida del Sonos".into()); return; }
                save("sonos-seed", &value); m.seed.set(value); m.data.update(|d| { d.selected.clear(); d.playback = Playback::default(); }); m.refresh.run(true);
            }>{move || if m.busy.get() { "Buscando…" } else { "Buscar Sonos" }}</button>
            <p role="status">{move || if !m.error.get().is_empty() { m.error.get() } else { m.data.get().message }}</p>
            <small>"Las barras son una animación de reproducción, no un análisis del audio. Pausa y siguiente dependen de los controles que ofrezca Sonos para la fuente actual."</small>
        </fieldset>
    }
}
