use serde_json::{json, Value};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::Mutex};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
pub struct ExportState(pub Mutex<Session>);
#[derive(Default)]
pub struct Session { id: String, phase: String, message: String, capture: Option<Value> }

fn element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let start=xml.find(&format!("<{tag}>"))?+tag.len()+2;
    let end=xml[start..].find(&format!("</{tag}>"))?+start;
    Some(&xml[start..end])
}
fn decode(text: &str) -> String {
    let mut output=String::new();let mut rest=text;
    while let Some(start)=rest.find('&') {
        output.push_str(&rest[..start]);rest=&rest[start..];
        let Some(end)=rest.find(';') else {output.push_str(rest);return output};
        let token=&rest[1..end];
        let c=match token {"amp"=>Some('&'),"lt"=>Some('<'),"gt"=>Some('>'),"quot"=>Some('"'),"apos"=>Some('\''),
            v if v.starts_with("#x")||v.starts_with("#X")=>u32::from_str_radix(&v[2..],16).ok().and_then(char::from_u32),
            v if v.starts_with('#')=>v[1..].parse().ok().and_then(char::from_u32),_=>None};
        if let Some(c)=c {output.push(c)} else {output.push_str(&rest[..=end])};rest=&rest[end+1..];
    }
    output.push_str(rest);output.trim().into()
}
fn identity(xml: &str, tag: &str) -> Option<(u32,String)> {
    let name=element(xml,tag)?;
    Some((element(name,"id")?.trim().parse().ok()?,decode(element(name,"str")?)))
}
fn xml_files(path: &Path, output: &mut Vec<PathBuf>) -> Result<(),String> {
    if !path.exists(){return Ok(())}
    let mut entries=std::fs::read_dir(path).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    entries.sort_by_key(|e|e.file_name());
    for entry in entries {
        if entry.file_name().to_string_lossy().to_lowercase().contains("backup"){continue}
        let kind=entry.file_type().map_err(|e|e.to_string())?;
        if kind.is_dir(){xml_files(&entry.path(),output)?}
        else if kind.is_file() && ["Music.xml","Chara.xml","Icon.xml","Plate.xml","Frame.xml","Title.xml","Partner.xml"].iter().any(|name|entry.file_name()==*name){output.push(entry.path())}
    }
    Ok(())
}
fn catalog(package: &Path) -> Result<(Vec<Value>,Vec<Value>),String> {
    let mut songs=BTreeMap::new();let mut items=BTreeMap::new();
    for root in ["Sinmai_Data/StreamingAssets","Data","options"] {
        let mut files=vec![];xml_files(&package.join(root),&mut files)?;
        for file in files {
            // C001 is the launcher's custom chart installation, including low IDs.
            if file.strip_prefix(package.join("options")).ok().and_then(|path|path.components().next()).is_some_and(|part|part.as_os_str().to_string_lossy().eq_ignore_ascii_case("C001")){continue}
            let xml=std::fs::read_to_string(&file).map_err(|e|format!("{}: {e}",file.display()))?;
            let Some((id,name))=identity(&xml,"name") else {return Err(format!("ID/nombre no válido: {}",file.display()))};
            if id==0||name.is_empty(){continue}
            let genre_data=identity(&xml,"genreName").or_else(||identity(&xml,"genre"));
            let genre=genre_data.as_ref().map(|(_,name)|name.clone()).unwrap_or_default();
            let filename=file.file_name().unwrap().to_string_lossy();
            if filename=="Music.xml" {
                if id>=20000 {continue}
                if genre_data.as_ref().is_some_and(|(genre_id,name)|*genre_id==100||name.eq_ignore_ascii_case("majdata")){continue}
                let song=json!({"id":id,"title":name,"genre":genre,"type":if id>=10000{"DX"}else{"STD"}});
                if songs.get(&id).is_some_and(|v:&Value|v["title"]!=song["title"]){return Err(format!("ID {id} tiene títulos diferentes en la instalación."))}
                songs.insert(id,song);
            } else {
                let kind=match filename.as_ref(){"Chara.xml"=>"character","Icon.xml"=>"icon","Plate.xml"=>"plate","Frame.xml"=>"frame","Title.xml"=>"title","Partner.xml"=>"partner",_=>continue};
                items.insert((kind.to_string(),id),json!({"kind":kind,"id":id,"name":name,"genre":genre}));
            }
        }
    }
    if songs.is_empty(){return Err("No encontré Music.xml oficiales en esta instalación de maimai.".into())}
    Ok((songs.into_values().collect(),items.into_values().collect()))
}
fn package_from_path(path: &Path) -> Option<PathBuf> {
    let start=if path.is_dir(){path}else{path.parent()?};
    for ancestor in start.ancestors(){
        if ancestor.join("Sinmai_Data/StreamingAssets").is_dir(){return Some(ancestor.into())}
        let package=ancestor.join("Package");if package.join("Sinmai_Data/StreamingAssets").is_dir(){return Some(package)}
    }
    None
}
fn trusted(label: &str, url: &tauri::Url) -> bool {
    label=="maimai-net"&&url.scheme()=="https"&&url.host_str()==Some("maimaidx.jp")&&url.port_or_known_default()==Some(443)&&url.path().starts_with("/maimai-mobile/")
}

#[tauri::command]
pub async fn maimai_open(app: AppHandle, game_path: String, full_profile: bool) -> Result<String,String> {
    if app.get_webview_window("maimai-net").is_some(){return Err("La ventana de NET ya está abierta. Termina o ciérrala antes de empezar otra captura.".into())}
    let package=match package_from_path(Path::new(&game_path)) {
        Some(path)=>path,
        None=>app.dialog().file().set_title("Selecciona Package de maimai").blocking_pick_folder().and_then(|p|p.into_path().ok()).ok_or("Selección cancelada")?,
    };
    let (songs,metadata)=catalog(&package)?;
    let base=if full_profile {
        let path=app.dialog().file().set_title("Exportación AquaDX de base de tu misma cuenta").add_filter("JSON",&["json"]).blocking_pick_file().and_then(|p|p.into_path().ok()).ok_or("Selección de perfil cancelada")?;
        let raw=std::fs::read_to_string(path).map_err(|e|e.to_string())?;
        let value:Value=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
        if value["gameId"]!="SDEZ"||!value["userData"].is_object(){return Err("El archivo no es un perfil AquaDX de maimai.".into())}
        Some(value)
    }else{None};
    let id=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos().to_string();
    *app.state::<ExportState>().0.lock().map_err(|e|e.to_string())?=Session{id:id.clone(),phase:"waiting".into(),message:"Inicia sesión en la ventana de NET y pulsa Extraer cuenta.".into(),capture:None};
    let options=json!({"session":id,"fullProfile":full_profile}).to_string();
    let script=format!("if(location.origin==='https://maimaidx.jp'){{{}\n{}\nconst opts={};RythmMaimaiNet.mount(opts,payload=>window.__TAURI__.core.invoke('maimai_submit',{{session:opts.session,payload}}));}}",include_str!("../../tools/maimai-export/core.js"),include_str!("../../tools/maimai-export/net-capture.js"),options);
    let data_dir=app.path().app_local_data_dir().map_err(|e|e.to_string())?.join("maimai-net-webview");
    let window=tauri::WebviewWindowBuilder::new(&app,"maimai-net",WebviewUrl::External("https://maimaidx.jp/maimai-mobile/home/".parse().unwrap()))
        .title("maimai DX NET · RythmFun").inner_size(1050.,800.).data_directory(data_dir)
        .initialization_script(script).on_navigation(|url|url.scheme()=="https")
        .build().map_err(|e|e.to_string())?;
    if let Some(main)=app.get_webview_window("main"){let _=main.set_always_on_top(false);}
    let cloned=app.clone();
    window.on_window_event(move|event|if matches!(event,tauri::WindowEvent::Destroyed){
        if let Ok(mut state)=cloned.state::<ExportState>().0.lock(){if state.phase!="ready"{state.phase="cancelled".into();state.message="Se cerró la ventana de NET.".into();}}
        if let Some(main)=cloned.get_webview_window("main"){let _=main.set_always_on_top(super::load_prefs_file(&cloned).always_on_top);let _=main.set_focus();}
    });
    let _=window.set_focus();
    Ok(json!({"session":id,"base":base,"catalog":songs,"metadata":metadata}).to_string())
}
#[tauri::command]
pub fn maimai_submit(app:AppHandle,window:WebviewWindow,session:String,payload:Value)->Result<(),String>{
    if !trusted(window.label(),&window.url().map_err(|e|e.to_string())?){return Err("Origen no autorizado".into())}
    if payload.to_string().len()>8*1024*1024{return Err("Captura demasiado grande".into())}
    let holder=app.state::<ExportState>();let mut state=holder.0.lock().map_err(|e|e.to_string())?;
    if state.id!=session||state.phase=="ready"||state.phase=="cancelled"{return Err("Sesión de extracción no activa".into())}
    match payload["kind"].as_str(){
        Some("progress")=>{state.phase="extracting".into();state.message=payload["message"].as_str().unwrap_or("").chars().take(240).collect();},
        Some("error")=>{state.phase="error".into();state.message=payload["message"].as_str().unwrap_or("Error de extracción").chars().take(240).collect();},
        Some("complete")=>{
            let capture=&payload["capture"];
            if !capture["userName"].is_string()||!capture["rows"].is_array(){return Err("Captura no válida".into())}
            state.capture=Some(capture.clone());state.phase="ready".into();state.message="Captura lista para revisar".into();
            drop(state);let _=window.close();
        },_=>return Err("Mensaje de extracción no válido".into()),
    }
    Ok(())
}
#[tauri::command]
pub fn maimai_poll(app:AppHandle,session:String)->Result<String,String>{
    let holder=app.state::<ExportState>();let state=holder.0.lock().map_err(|e|e.to_string())?;
    if state.id!=session{return Err("La extracción ya no está activa".into())}
    Ok(json!({"phase":state.phase,"message":state.message,"capture":state.capture}).to_string())
}
#[tauri::command]
pub async fn maimai_save(app:AppHandle,data:String,report:String,filename:String)->Result<Option<String>,String>{
    let parsed:Value=serde_json::from_str(&data).map_err(|e|e.to_string())?;
    let _:Value=serde_json::from_str(&report).map_err(|e|e.to_string())?;
    if parsed["gameId"]!="SDEZ"&&!parsed["userMusicList"].is_array(){return Err("Exportación no válida".into())}
    let safe:String=filename.chars().map(|c|if c.is_control()||"<>:\"/\\|?*".contains(c){'_'}else{c}).collect();
    let Some(file)=app.dialog().file().set_title("Guardar exportación para AquaDX").set_file_name(safe).add_filter("JSON",&["json"]).blocking_save_file() else{return Ok(None)};
    let mut path=file.into_path().map_err(|e|e.to_string())?;if path.extension().is_none(){path.set_extension("json");}
    let report_path=path.with_file_name(format!("{}_informe.json",path.file_stem().unwrap_or_default().to_string_lossy()));
    write_pair(&path,&report_path,&data,&report)?;
    Ok(Some(path.to_string_lossy().into()))
}
fn write_pair(path:&Path,report_path:&Path,data:&str,report:&str)->Result<(),String>{
    use std::io::Write;
    let mut first=std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|format!("Elige un archivo nuevo: {e}"))?;
    let mut second=match std::fs::OpenOptions::new().write(true).create_new(true).open(report_path){Ok(f)=>f,Err(e)=>{drop(first);let _=std::fs::remove_file(path);return Err(e.to_string())}};
    if let Err(e)=first.write_all(data.as_bytes()).and_then(|_|second.write_all(report.as_bytes())){drop(first);drop(second);let _=std::fs::remove_file(path);let _=std::fs::remove_file(report_path);return Err(e.to_string())}
    Ok(())
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn remote_bridge_is_bound_to_the_net_window_and_origin(){
        assert!(trusted("maimai-net",&"https://maimaidx.jp/maimai-mobile/home/".parse().unwrap()));
        for (label,url) in [("main","https://maimaidx.jp/maimai-mobile/home/"),("maimai-net","https://example.com/maimai-mobile/home/"),("maimai-net","http://maimaidx.jp/maimai-mobile/home/"),("maimai-net","https://maimaidx.jp/other/")]{assert!(!trusted(label,&url.parse().unwrap()));}
    }
    #[test]fn xml_keeps_item_variant_genres_and_decodes_names(){assert_eq!(identity("<name><id>105</id><str>A &amp; B &#x266B;</str></name>","name"),Some((105,"A & B ♫".into())));}
    #[test]fn catalog_excludes_custom_ids_even_when_they_share_official_titles(){
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("rfl-net-catalog-{}-{nonce}",std::process::id()));
        for (folder,id,genre_id,genre) in [("Sinmai_Data/StreamingAssets/A000/music",1,1,"maimai"),("options/L100/music",10001,1,"maimai"),("options/C001/music",9000,1,"maimai"),("options/C001/music",19000,100,"majdata"),("options/Other/music",9001,100,"maimai"),("options/Other/music",19001,1,"MAJDATA")]{
            let dir=root.join(folder).join(id.to_string());std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("Music.xml"),format!("<MusicData><name><id>{id}</id><str>Shared title</str></name><genreName><id>{genre_id}</id><str>{genre}</str></genreName></MusicData>")).unwrap();
        }
        let (songs,_)=catalog(&root).unwrap();
        assert_eq!(songs.iter().map(|song|song["id"].as_u64().unwrap()).collect::<Vec<_>>(),vec![1,10001]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
