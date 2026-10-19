use crate::backend::{self,Game};
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use std::time::Duration;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module="/src/js/maimai.js")]
extern "C" {
    #[wasm_bindgen(catch,js_name=convertMaimai)] fn convert(context:&str,capture:&str)->Result<String,JsValue>;
    #[wasm_bindgen(js_name=rememberMaimai)] fn remember(path:&str,context:&str);
    #[wasm_bindgen(js_name=recallMaimai)] fn recall(path:&str)->Option<String>;
}
#[derive(Clone,Deserialize)]
struct Converted { data:String,report:String,filename:String,summary:Summary }
#[derive(Clone,Deserialize)]
#[serde(rename_all="camelCase")]
struct Summary { user_name:String,score_records:usize,unmatched:usize,rating:Option<u32>,characters:usize,items:usize,history:usize,history_skipped:usize,dx_score:Option<u64>,profile_warnings:usize }

#[component]
pub fn MaimaiTool(g:RwSignal<Game>)->impl IntoView {
    let initial=recall(&g.with_untracked(|game|game.path.clone()));
    let remembered_full=initial.as_ref().and_then(|raw|serde_json::from_str::<serde_json::Value>(raw).ok()).map(|value|!value["base"].is_null()).unwrap_or(true);
    let busy=RwSignal::new(initial.is_some());
    let context=RwSignal::new(initial);
    let polling=RwSignal::new(false);
    let full_profile=RwSignal::new(remembered_full);
    let message=RwSignal::new(String::new());
    let error=RwSignal::new(false);
    let converted=RwSignal::new(None::<Converted>);
    let saving=RwSignal::new(false);
    let start=move |_| {
        if busy.get_untracked(){return}
        busy.set(true);error.set(false);converted.set(None);message.set("Preparando la exportación…".into());
        let path=g.with_untracked(|game|game.path.clone());
        spawn_local(async move {
            match backend::maimai_open(&path,full_profile.get_untracked()).await {
                Ok(value)=>{remember(&path,&value);context.set(Some(value));message.set("Inicia sesión en la ventana de NET y pulsa Extraer cuenta.".into());},
                Err(e)=>{message.set(e);error.set(true);busy.set(false);},
            }
        });
    };
    let timer=set_interval_with_handle(move||{
        if !busy.get_untracked()||polling.get_untracked(){return}
        let Some(raw)=context.get_untracked() else{return};
        let Some(session)=serde_json::from_str::<serde_json::Value>(&raw).ok().and_then(|v|v["session"].as_str().map(str::to_owned)) else{return};
        polling.set(true);
        spawn_local(async move {
            match backend::maimai_poll(&session).await.and_then(|raw|serde_json::from_str::<serde_json::Value>(&raw).map_err(|e|e.to_string())) {
                Ok(state)=>{
                    message.set(state["message"].as_str().unwrap_or("").into());error.set(state["phase"]=="error");
                    if state["phase"]=="cancelled" {busy.set(false);}
                    if state["phase"]=="ready" {
                        let result=convert(&raw,&state["capture"].to_string()).map_err(backend::js_err).and_then(|value|serde_json::from_str::<Converted>(&value).map_err(|e|e.to_string()));
                        match result {Ok(result)=>{converted.set(Some(result));message.set("Captura lista. Revisa el resumen antes de guardar.".into());},Err(e)=>{error.set(true);message.set(e);}}
                        busy.set(false);
                    }
                },
                Err(e)=>{message.set(e);error.set(true);busy.set(false);},
            }
            polling.set(false);
        });
    },Duration::from_secs(1));
    if let Ok(timer)=timer {on_cleanup(move||timer.clear());}
    let save=move |_| {
        let Some(result)=converted.get_untracked() else{return};if saving.get_untracked(){return}
        saving.set(true);
        spawn_local(async move {
            match backend::maimai_save(&result.data,&result.report,&result.filename).await {
                Ok(Some(path))=>{message.set(format!("Exportación e informe guardados: {path}"));error.set(false);},
                Ok(None)=>{},Err(e)=>{message.set(e);error.set(true);},
            }
            saving.set(false);
        });
    };
    view! {
        <details class="maimai-tool">
            <summary>"Cuenta de maimai DX NET"</summary>
            <p>"Extrae tu cuenta desde la web oficial y guarda un JSON para AquaDX. Inicia sesión en la ventana de RythmFun; la sesión queda guardada para la próxima vez."</p>
            <label class="maimai-mode"><input type="checkbox" prop:checked=move||full_profile.get() prop:disabled=move||busy.get() on:change=move|e|{full_profile.set(event_target_checked(&e));converted.set(None);}/><span>"Perfil completo: rating, personajes, cosméticos y últimas partidas. Selecciona una exportación AquaDX de base de tu misma cuenta."</span></label>
            <p class="note">{move||if full_profile.get(){"La exportación completa combina tu base con los datos de NET. El historial es parcial; B35/B15, mapas y rangos internos no se reconstruyen."}else{"Solo scores: añade récords sin reemplazar el perfil de AquaDX. No necesita un perfil de base."}}</p>
            {backend::is_tauri().then(||view!{<div class="actions"><button prop:disabled=move||busy.get()||saving.get() on:click=start>{move||if busy.get(){"Extrayendo…"}else{"Abrir maimai DX NET"}}</button></div>})}
            {(!backend::is_tauri()).then(||view!{<p class="note">"La extracción con sesión propia está disponible en la aplicación de escritorio."</p>})}
            <p role="status" class="note" class:error=move||error.get()>{message}</p>
            {move||converted.get().map(|result|{
                let s=result.summary;
                let save_label=if s.rating.is_some(){"Guardar perfil e informe"}else{"Guardar scores e informe"};
                view!{
                    <div class="maimai-summary"><strong>{s.user_name}</strong><p>{format!("{} récords · {} sin correspondencia",s.score_records,s.unmatched)}</p>
                        {s.rating.map(|rating|view!{<p>{format!("Rating: {rating} · DX Score: {}",s.dx_score.unwrap_or(0))}</p><p>{format!("{} personajes · {} cosméticos · {} partidas recientes añadidas",s.characters,s.items,s.history)}</p><p class="note">{format!("{} partidas sin canción identificada · {} objetos sin ID inequívoco",s.history_skipped,s.profile_warnings)}</p>})}
                    </div>
                    <details><summary>"Ver informe de exportación"</summary><pre class="maimai-report">{result.report}</pre></details>
                    <button prop:disabled=move||saving.get() on:click=save>{move||if saving.get(){"Guardando…"}else{save_label}}</button>
                }
            })}
        </details>
    }
}
