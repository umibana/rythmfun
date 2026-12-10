use leptos::prelude::*;
use serde::Deserialize;

#[derive(Clone, Default, Deserialize)]
pub struct PairingLink {
    pub url: String,
    pub qr_svg: String,
}

#[derive(Clone, Default, Deserialize)]
pub struct Status {
    pub enabled: bool,
    pub connected: bool,
    pub links: Vec<PairingLink>,
}

#[component]
pub fn RemoteControlSettings() -> impl IntoView {
    let state = RwSignal::new(Status::default());
    let error = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let selected = RwSignal::new(0usize);
    let action = Callback::new(move |command: &'static str| {
        if busy.get_untracked() { return; }
        busy.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            let result = crate::backend::remote_control(command).await;
            // Settings can unmount while the request is finishing.
            if busy.is_disposed() { return; }
            busy.set(false);
            match result {
                Ok(value) => { state.set(value); error.set(String::new()); selected.set(0); }
                Err(message) => error.set(message),
            }
        });
    });
    Effect::new(move |_| action.run("remote_control_status"));
    view! {
        <fieldset class="remote-control-settings">
            <legend>"Control desde el teléfono"</legend>
            <p>"Usa el teléfono como touchpad y teclado en tu red local. Guarda el enlace en favoritos: no necesita código y se reconecta al volver a abrirlo."</p>
            <div class="actions">
                <button disabled=move || busy.get() || !crate::backend::is_tauri()
                    on:click=move |_| action.run(if state.get_untracked().enabled { "remote_control_stop" } else { "remote_control_start" })>
                    {move || if busy.get() { "Espera…" } else if state.get().enabled { "Desactivar control" } else { "Activar control" }}
                </button>
                <button disabled=move || busy.get() || !state.get().enabled on:click=move |_| action.run("remote_control_status")>"Actualizar conexión"</button>
            </div>
            <p role="status">{move || if !error.get().is_empty() { error.get() } else if !crate::backend::is_tauri() { "Disponible en la aplicación de Windows.".into() } else if state.get().connected { "Teléfono conectado.".into() } else if state.get().enabled { "Activo. Abre el enlace guardado en tu teléfono o escanea el QR una vez.".into() } else { "Desactivado. Se recordará esta elección al reiniciar.".into() }}</p>
            <Show when=move || state.get().enabled>
                <label>"Dirección del gabinete"
                    <select prop:value=move || selected.get().to_string() on:change=move |e| selected.set(event_target_value(&e).parse().unwrap_or(0))>
                        {move || state.get().links.iter().enumerate().map(|(i, link)| {
                            let label = link.url.split('#').next().unwrap_or_default().to_owned();
                            view! { <option value=i.to_string()>{label}</option> }
                        }).collect_view()}
                    </select>
                </label>
                <div class="remote-pairing">
                    <div class="remote-qr" role="img" aria-label="QR para conectar el teléfono"
                        inner_html=move || state.get().links.get(selected.get()).map(|l| l.qr_svg.clone()).unwrap_or_default()/>
                    <div>
                        <p>"Abre este enlace en el teléfono y guárdalo en favoritos. El QR es opcional:"</p>
                        <code class="remote-url">{move || state.get().links.get(selected.get()).map(|l| l.url.clone()).unwrap_or_default()}</code>
                        <p>"Si no abre, prueba otra dirección de la lista. Si Windows pregunta, permite el acceso del launcher en tu red privada."</p>
                        <small>"Sin contraseña dentro de tu red local. La dirección usa siempre el puerto 7421. El control se inicia con el launcher y recuerda si lo desactivas. Puedes mantener el mismo enlace al volver a activarlo."</small>
                    </div>
                </div>
            </Show>
        </fieldset>
    }
}
