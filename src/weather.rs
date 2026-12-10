use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, time::Duration};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/src/js/weather.js")]
extern "C" {
    #[wasm_bindgen(catch, js_name = getSantiagoWeather)]
    async fn get_santiago_weather() -> Result<JsValue, JsValue>;
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Conditions {
    temperature: f64,
    description: String,
    icon: String,
    observed_at: f64,
    stale: bool,
    offline: bool,
}

fn observation_time(timestamp: f64) -> String {
    let options = js_sys::Object::new();
    for (key, value) in [("hour", "2-digit"), ("minute", "2-digit"), ("hourCycle", "h23"), ("timeZone", "America/Santiago")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    js_sys::Date::new(&timestamp.into()).to_locale_time_string_with_options("es-CL", &options).into()
}

#[component]
pub fn Weather() -> impl IntoView {
    let conditions = RwSignal::new(None::<Result<Conditions, String>>);
    let alive = Arc::new(AtomicBool::new(true));
    let active = alive.clone();
    let refresh = Callback::new(move |()| {
        let active = active.clone();
        spawn_local(async move {
            let result = match get_santiago_weather().await {
                Ok(data) => serde_wasm_bindgen::from_value::<Conditions>(data).map_err(|e| e.to_string()),
                Err(error) => Err(crate::backend::js_err(error)),
            };
            if active.load(Ordering::Relaxed) { conditions.set(Some(result)); }
        });
    });
    refresh.run(());
    let interval = set_interval_with_handle(move || refresh.run(()), Duration::from_secs(15 * 60)).ok();
    on_cleanup(move || {
        alive.store(false, Ordering::Relaxed);
        if let Some(interval) = interval { interval.clear(); }
    });
    view! {
        <section class="weather-widget" aria-label="Clima de Santiago de Chile">
            <span class="weather-label">"Clima de Santiago"</span>
            <div class="weather-conditions" role="status">
                {move || match conditions.get() {
                    Some(Ok(data)) => {
                        let updated = format!("{} · {}", if data.offline { "Sin conexión" } else if data.stale { "Dato anterior" } else { "Actualizado" }, observation_time(data.observed_at));
                        view! {
                            <div class="weather-temperature"><span class="weather-icon" aria-hidden="true">{data.icon}</span><span>{format!("{:.0}°C", data.temperature)}</span></div>
                            <span class="weather-description">{data.description}</span>
                            <small class="weather-updated" class:stale=data.stale>{updated}</small>
                        }.into_any()
                    },
                    Some(Err(error)) => view! { <span class="weather-unavailable" title=error>"Clima no disponible"</span><small>"Se reintentará automáticamente"</small> }.into_any(),
                    None => view! { <span class="weather-unavailable">"Consultando clima…"</span> }.into_any(),
                }}
            </div>
        </section>
    }
}
