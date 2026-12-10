use serde::{Serialize, Deserialize};
use std::{collections::BTreeSet, io::Read, net::{Ipv4Addr, UdpSocket}, sync::Mutex, time::{Duration, Instant}};
use reqwest::blocking::Client;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Room { pub id: String, pub name: String, pub host: String }
#[derive(Clone, Debug, Default, Serialize)]
pub struct Playback {
    pub title: String, pub artist: String, pub album: String, pub art: String,
    pub state: String, pub can_pause: bool, pub can_play: bool, pub can_next: bool, pub can_previous: bool,
    pub volume: Option<u8>, pub muted: Option<bool>,
}
fn local_host(value: &str) -> Result<Ipv4Addr, String> {
    value.parse::<Ipv4Addr>().ok().filter(|ip| ip.is_private() && !ip.is_unspecified())
        .ok_or_else(|| "Escribe una IP local del Sonos, por ejemplo 192.168.8.20".into())
}
fn document(xml: &str) -> Result<roxmltree::Document<'_>, String> {
    roxmltree::Document::parse(xml).map_err(|_| "Sonos entregó una respuesta XML no válida".into())
}
fn text(doc: &roxmltree::Document<'_>, name: &str) -> String {
    doc.descendants().find(|n| n.is_element() && n.tag_name().name() == name)
        .and_then(|n| n.text()).unwrap_or_default().trim().to_owned()
}
fn url_host(url: &str) -> Option<String> {
    let url = reqwest::Url::parse(url).ok()?;
    if url.scheme() != "http" || url.port_or_known_default() != Some(1400) { return None; }
    let host = url.host_str()?;
    local_host(host).ok().map(|ip| ip.to_string())
}
fn groups(xml: &str) -> Result<Vec<Room>, String> {
    let doc = document(xml)?;
    let mut rooms = Vec::new();
    for group in doc.descendants().filter(|n| n.has_tag_name("ZoneGroup")) {
        let id = group.attribute("Coordinator").unwrap_or_default();
        let members: Vec<_> = group.children().filter(|n| n.has_tag_name("ZoneGroupMember")).collect();
        let Some(coordinator) = members.iter().find(|n| n.attribute("UUID") == Some(id)) else { continue };
        let Some(host) = coordinator.attribute("Location").and_then(url_host) else { continue };
        let name = members.iter().filter(|n| n.attribute("Invisible") != Some("1"))
            .filter_map(|n| n.attribute("ZoneName")).collect::<Vec<_>>().join(" + ");
        if !id.is_empty() && !name.is_empty() { rooms.push(Room { id: id.into(), name, host }); }
    }
    rooms.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(rooms)
}
fn metadata(position: &str, transport: &str, actions: &str, host: &str) -> Result<Playback, String> {
    let pos = document(position)?; let state = document(transport)?; let controls = document(actions)?;
    let mut p = Playback { state: text(&state, "CurrentTransportState"), ..Playback::default() };
    let actions = text(&controls, "Actions");
    let allows = |action| actions.split(',').any(|a| a.trim() == action);
    p.can_play = allows("Play"); p.can_pause = allows("Pause"); p.can_next = allows("Next"); p.can_previous = allows("Previous");
    if let Ok(didl) = document(&text(&pos, "TrackMetaData")) {
        p.title = text(&didl, "title"); p.artist = text(&didl, "creator"); p.album = text(&didl, "album");
        let stream = text(&didl, "streamContent");
        if stream.contains("TYPE=SNG|") {
            for field in stream.split('|') {
                if let Some((key, value)) = field.split_once(' ') {
                    let value = value.trim();
                    if !value.is_empty() {
                        match key { "TITLE" => p.title = value.into(), "ARTIST" => p.artist = value.into(), "ALBUM" => p.album = value.into(), _ => {} }
                    }
                }
            }
        } else if !stream.is_empty() && stream != "NOT_IMPLEMENTED" { p.title = stream; }
        let art = text(&didl, "albumArtURI");
        p.art = if art.starts_with('/') && !art.starts_with("//") { format!("http://{host}:1400{art}") }
            else if art.starts_with("https://") || art.starts_with("http://") { art } else { String::new() };
    }
    Ok(p)
}

#[derive(Default, Serialize)]
pub struct Snapshot { rooms: Vec<Room>, selected: String, playback: Playback, message: String }
#[derive(Default)]
pub struct SonosState { rooms: Vec<Room>, searched: Option<Instant>, seed: String, cache: Option<std::path::PathBuf> }
const AV: &str = "AVTransport";
const GROUP_AUDIO: &str = "GroupRenderingControl";
fn client() -> Result<Client, String> {
    Client::builder().no_proxy().timeout(Duration::from_secs(2)).connect_timeout(Duration::from_secs(1))
        .redirect(reqwest::redirect::Policy::none()).build().map_err(|e| e.to_string())
}
fn group_volume(client: &Client, base: &str) -> Result<u8, String> {
    soap_at(client, base, GROUP_AUDIO, "SnapshotGroupVolume", "<InstanceID>0</InstanceID>")?;
    let xml = soap_at(client, base, GROUP_AUDIO, "GetGroupVolume", "<InstanceID>0</InstanceID>")?;
    text(&document(&xml)?, "CurrentVolume").parse::<u8>().ok().filter(|v| *v <= 100).ok_or("Volumen Sonos no válido".into())
}
fn group_mute(client: &Client, base: &str) -> Result<bool, String> {
    let xml = soap_at(client, base, GROUP_AUDIO, "GetGroupMute", "<InstanceID>0</InstanceID>")?;
    match text(&document(&xml)?, "CurrentMute").as_str() { "1" | "true" => Ok(true), "0" | "false" => Ok(false), _ => Err("Estado de mute Sonos no válido".into()) }
}
fn audio_command(client: &Client, base: &str, action: &str) -> Result<(), String> {
    let (method, field, value) = match action {
        "VolumeDown" | "VolumeUp" => {
            let current = group_volume(client, base)?;
            let volume = if action == "VolumeUp" { current.saturating_add(5).min(100) } else { current.saturating_sub(5) };
            ("SetGroupVolume", "DesiredVolume", volume)
        },
        "ToggleMute" => ("SetGroupMute", "DesiredMute", u8::from(!group_mute(client, base)?)),
        _ => return Err("Control de volumen no permitido".into()),
    };
    soap_at(client, base, GROUP_AUDIO, method, &format!("<InstanceID>0</InstanceID><{field}>{value}</{field}>")).map(|_| ())
}
fn soap(client: &Client, host: &str, service: &str, action: &str, args: &str) -> Result<String, String> {
    local_host(host)?;
    soap_at(client, &format!("http://{host}:1400"), service, action, args)
}
fn soap_at(client: &Client, base: &str, service: &str, action: &str, args: &str) -> Result<String, String> {
    let url = if service == AV || service == GROUP_AUDIO { format!("{base}/MediaRenderer/{service}/Control") } else { format!("{base}/{service}/Control") };
    let body = format!(r#"<?xml version="1.0"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:{action} xmlns:u="urn:schemas-upnp-org:service:{service}:1">{args}</u:{action}></s:Body></s:Envelope>"#);
    let response = client.post(&url).header("Content-Type", "text/xml; charset=\"utf-8\"")
        .header("SOAPACTION", format!("\"urn:schemas-upnp-org:service:{service}:1#{action}\""))
        .body(body).send().map_err(|_| "No se pudo conectar con Sonos".to_owned())?;
    if !response.status().is_success() { return Err("Sonos no permite esta operación para la fuente actual".into()); }
    let mut bytes = Vec::new();
    response.take(524_289).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() > 524_288 { return Err("Respuesta Sonos demasiado grande".into()); }
    String::from_utf8(bytes).map_err(|_| "Respuesta Sonos no válida".into())
}
fn discover() -> Vec<String> {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else { return Vec::new() };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(200)));
    let request = b"M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: urn:schemas-upnp-org:device:ZonePlayer:1\r\n\r\n";
    let _ = socket.send_to(request, "239.255.255.250:1900");
    let end = Instant::now() + Duration::from_secs(2);
    let mut hosts = BTreeSet::new(); let mut buffer = [0; 8192];
    while Instant::now() < end {
        if let Ok((len, _)) = socket.recv_from(&mut buffer) {
            for line in String::from_utf8_lossy(&buffer[..len]).lines() {
                if let Some((key, value)) = line.split_once(':') {
                    if key.eq_ignore_ascii_case("location") { if let Some(host) = url_host(value.trim()) { hosts.insert(host); } }
                }
            }
        }
    }
    hosts.into_iter().take(16).collect()
}
impl SonosState {
    pub fn with_cache(path: std::path::PathBuf) -> Self {
        let rooms: Vec<Room> = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { rooms: rooms.into_iter().filter(|r| local_host(&r.host).is_ok()).take(16).collect(), cache: Some(path), ..Self::default() }
    }
    fn update_rooms(&mut self, client: &Client, seed: &str, force: bool) -> Result<(), String> {
        if !seed.is_empty() { local_host(seed)?; }
        if !force && self.seed == seed && self.searched.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) { return Ok(()); }
        let mut hosts = Vec::new();
        if !seed.is_empty() { hosts.push(seed.to_owned()); }
        hosts.extend(self.rooms.iter().map(|r| r.host.clone()));
        if let Some(path) = &self.cache {
            let cached: Vec<Room> = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            hosts.extend(cached.into_iter().filter(|r| local_host(&r.host).is_ok()).take(16).map(|r| r.host));
        }
        if hosts.is_empty() || force { hosts.extend(discover()); }
        let mut seen = BTreeSet::new();
        self.seed = seed.into(); self.searched = Some(Instant::now());
        for host in hosts.into_iter().filter(|h| seen.insert(h.clone())).take(8) {
            if let Ok(response) = soap(client, &host, "ZoneGroupTopology", "GetZoneGroupState", "") {
                if let Ok(doc) = document(&response) {
                    if let Ok(found) = groups(&text(&doc, "ZoneGroupState")) {
                        if !found.is_empty() {
                            self.rooms = found;
                            if let Some(path) = &self.cache {
                                if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
                                if let Ok(bytes) = serde_json::to_vec(&self.rooms) { let _ = std::fs::write(path, bytes); }
                            }
                            return Ok(());
                        }
                    }
                }
            }
        }
        self.rooms.clear();
        Ok(())
    }
    fn snapshot(&mut self, preferred: &str, seed: &str, force: bool) -> Result<Snapshot, String> {
        let client = client()?; self.update_rooms(&client, seed, force)?;
        if self.rooms.is_empty() { return Ok(Snapshot { message: "Sin Sonos detectados · busca en Settings → Sistema".into(), ..Snapshot::default() }); }
        let mut selected = self.rooms.iter().find(|r| r.id == preferred).cloned();
        let mut transport = None;
        if preferred.is_empty() {
            for room in &self.rooms {
                if let Ok(value) = soap(&client, &room.host, AV, "GetTransportInfo", "<InstanceID>0</InstanceID>") {
                    let playing = document(&value).is_ok_and(|d| text(&d, "CurrentTransportState") == "PLAYING");
                    if selected.is_none() || playing { selected = Some(room.clone()); transport = Some(value); }
                    if playing { break; }
                }
            }
        }
        let Some(room) = selected else { return Ok(Snapshot { rooms: self.rooms.clone(), message: "El grupo elegido ya no está disponible; elige otro en Settings".into(), ..Snapshot::default() }) };
        let result = (|| {
            let transport = match transport { Some(value) => value, None => soap(&client, &room.host, AV, "GetTransportInfo", "<InstanceID>0</InstanceID>")? };
            let pos = soap(&client, &room.host, AV, "GetPositionInfo", "<InstanceID>0</InstanceID>")?;
            let actions = soap(&client, &room.host, AV, "GetCurrentTransportActions", "<InstanceID>0</InstanceID>").unwrap_or_else(|_| "<r/>".into());
            let mut playback = metadata(&pos, &transport, &actions, &room.host)?;
            let base = format!("http://{}:1400", room.host);
            playback.volume = group_volume(&client, &base).ok();
            playback.muted = group_mute(&client, &base).ok();
            Ok::<_, String>(playback)
        })();
        match result {
            Ok(playback) => Ok(Snapshot { rooms: self.rooms.clone(), selected: room.id, playback, message: String::new() }),
            Err(e) => { self.searched = None; Ok(Snapshot { rooms: self.rooms.clone(), message: e, ..Snapshot::default() }) }
        }
    }
    fn control(&mut self, room: &str, action: &str) -> Result<(), String> {
        if !["Play", "Pause", "Next", "Previous", "VolumeDown", "VolumeUp", "ToggleMute"].contains(&action) { return Err("Control Sonos no permitido".into()); }
        let client = client()?;
        let seed = self.seed.clone(); self.update_rooms(&client, &seed, true)?;
        let target = self.rooms.iter().find(|r| r.id == room).ok_or("El grupo Sonos ya no está disponible")?;
        if ["VolumeDown", "VolumeUp", "ToggleMute"].contains(&action) {
            return audio_command(&client, &format!("http://{}:1400", target.host), action);
        }
        let allowed = soap(&client, &target.host, AV, "GetCurrentTransportActions", "<InstanceID>0</InstanceID>")?;
        if !text(&document(&allowed)?, "Actions").split(',').any(|a| a.trim() == action) { return Err("Este control no está disponible para la fuente actual".into()); }
        let args = if action == "Play" { "<InstanceID>0</InstanceID><Speed>1</Speed>" } else { "<InstanceID>0</InstanceID>" };
        soap(&client, &target.host, AV, action, args).map(|_| ())
    }
}
#[tauri::command]
pub async fn sonos_snapshot(state: tauri::State<'_, std::sync::Arc<Mutex<SonosState>>>, preferred: String, seed: String, refresh: bool) -> Result<Snapshot, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.lock().map_err(|_| "Sonos ocupado".to_owned())?.snapshot(&preferred, seed.trim(), refresh))
        .await.map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn sonos_control(state: tauri::State<'_, std::sync::Arc<Mutex<SonosState>>>, room: String, action: String) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.lock().map_err(|_| "Sonos ocupado".to_owned())?.control(&room, &action))
        .await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn group_volume_clamps_at_limits_and_mute_preserves_volume() {
        use std::{io::Write, net::TcpListener};
        for (action, current, expected) in [("VolumeUp", "98", "100"), ("VolumeDown", "2", "0"), ("ToggleMute", "1", "0"), ("ToggleMute", "0", "1")] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let mute = action == "ToggleMute";
            let server = std::thread::spawn(move || {
                let methods = if mute { vec!["GetGroupMute", "SetGroupMute"] } else { vec!["SnapshotGroupVolume", "GetGroupVolume", "SetGroupVolume"] };
                for method in methods {
                    let (mut stream, _) = listener.accept().unwrap();
                    stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                    let mut request = Vec::new(); let mut buf = [0; 2048];
                    loop { let n = stream.read(&mut buf).unwrap(); if n == 0 { break; } request.extend_from_slice(&buf[..n]); if String::from_utf8_lossy(&request).contains("</s:Envelope>") { break; } }
                    let request = String::from_utf8(request).unwrap();
                    assert!(request.starts_with("POST /MediaRenderer/GroupRenderingControl/Control HTTP/1.1"));
                    assert!(request.contains(&format!("GroupRenderingControl:1#{method}")));
                    if method.starts_with("Set") {
                        let field = if mute { "DesiredMute" } else { "DesiredVolume" };
                        assert!(request.contains(&format!("<{field}>{expected}</{field}>")), "{request}");
                        assert!(!request.contains(if mute { "DesiredVolume" } else { "DesiredMute" }));
                    }
                    let field = if mute { "CurrentMute" } else { "CurrentVolume" };
                    let body = format!("<r><{field}>{current}</{field}></r>");
                    write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
                }
            });
            audio_command(&client().unwrap(), &base, action).unwrap();
            server.join().unwrap();
        }
    }
    // Explicit opt-in diagnostic: reads playback only; never changes speaker state.
    #[test]
    #[ignore]
    fn live_sonos_snapshot() {
        let seed = std::env::var("SONOS_SEED").expect("Set SONOS_SEED to a local Sonos IPv4 address");
        let mut state = std::env::var("SONOS_CACHE").map(|p| SonosState::with_cache(p.into())).unwrap_or_default();
        let snapshot = state.snapshot("", &seed, false).unwrap();
        assert!(!snapshot.rooms.is_empty(), "No Sonos groups returned");
        println!("{}", serde_json::to_string_pretty(&snapshot).unwrap());
    }
    #[test]
    fn soap_uses_real_sonos_routes_and_action_envelopes() {
        use std::{io::Write, net::TcpListener};
        for (service, action, expected) in [("ZoneGroupTopology", "GetZoneGroupState", "/ZoneGroupTopology/Control"), (AV, "GetPositionInfo", "/MediaRenderer/AVTransport/Control"), ("GroupRenderingControl", "GetGroupVolume", "/MediaRenderer/GroupRenderingControl/Control")] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut request = Vec::new(); let mut buf = [0; 2048];
                loop {
                    let n = stream.read(&mut buf).unwrap(); if n == 0 { break; } request.extend_from_slice(&buf[..n]);
                    if String::from_utf8_lossy(&request).contains("</s:Envelope>") { break; }
                }
                let body = "<r><Actions>Pause</Actions></r>";
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
                String::from_utf8(request).unwrap()
            });
            let reply = soap_at(&client().unwrap(), &base, service, action, "<InstanceID>0</InstanceID>").unwrap();
            let request = server.join().unwrap();
            assert!(request.starts_with(&format!("POST {expected} HTTP/1.1")), "{request}");
            assert!(request.contains(&format!("urn:schemas-upnp-org:service:{service}:1#{action}")));
            assert!(request.contains("<InstanceID>0</InstanceID>"));
            assert_eq!(text(&document(&reply).unwrap(), "Actions"), "Pause");
        }
    }
    #[test]
    fn only_local_literal_addresses_are_accepted() {
        assert!(local_host("192.168.8.20").is_ok());
        for bad in ["8.8.8.8", "127.0.0.1", "169.254.169.254", "http://192.168.8.2", "192.168.8.2:1400", "example.com"] {
            assert!(local_host(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn rooms_route_to_coordinator_and_skip_invisible_satellites() {
        let rooms = groups(r#"<ZoneGroups><ZoneGroup Coordinator="A"><ZoneGroupMember UUID="B" ZoneName="Living" Location="http://192.168.8.12:1400/xml/device_description.xml"/><ZoneGroupMember UUID="A" ZoneName="Kitchen" Location="http://192.168.8.11:1400/xml/device_description.xml"/><ZoneGroupMember UUID="C" ZoneName="Sub" Invisible="1" Location="http://192.168.8.13:1400/xml/device_description.xml"/></ZoneGroup></ZoneGroups>"#).unwrap();
        assert_eq!(rooms.len(), 1);
        assert_eq!(rooms[0].host, "192.168.8.11");
        assert!(rooms[0].name.contains("Living"));
        assert!(rooms[0].name.contains("Kitchen"));
        assert!(!rooms[0].name.contains("Sub"));
    }
    #[test]
    fn decodes_escaped_airplay_metadata_and_advertised_actions() {
        let position = r#"<Envelope><TrackMetaData>&lt;DIDL-Lite xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/"&gt;&lt;item&gt;&lt;dc:title&gt;Rock &amp;amp; Roll&lt;/dc:title&gt;&lt;dc:creator&gt;Artist&lt;/dc:creator&gt;&lt;upnp:albumArtURI&gt;/getaa?x=1&amp;amp;y=2&lt;/upnp:albumArtURI&gt;&lt;/item&gt;&lt;/DIDL-Lite&gt;</TrackMetaData></Envelope>"#;
        let p = metadata(position, "<r><CurrentTransportState>PLAYING</CurrentTransportState></r>", "<r><Actions>Pause,Stop</Actions></r>", "192.168.8.11").unwrap();
        assert_eq!(p.title, "Rock & Roll"); assert_eq!(p.artist, "Artist");
        assert_eq!(p.art, "http://192.168.8.11:1400/getaa?x=1&y=2");
        assert!(p.can_pause); assert!(!p.can_next); assert!(!p.can_play);
        assert_eq!(p.state, "PLAYING");
    }
    #[test]
    fn missing_metadata_does_not_fabricate_a_track() {
        let p = metadata("<r><TrackMetaData>NOT_IMPLEMENTED</TrackMetaData></r>", "<r><CurrentTransportState>STOPPED</CurrentTransportState></r>", "<r/>", "192.168.8.11").unwrap();
        assert!(p.title.is_empty()); assert!(p.art.is_empty()); assert!(!p.can_next);
        assert!(metadata("broken", "<r/>", "<r/>", "192.168.8.11").is_err());
    }
    #[test]
    fn apple_music_radio_tags_are_displayed_as_song_information() {
        let p = metadata(r#"<r><TrackMetaData>&lt;DIDL-Lite xmlns:r="urn:schemas-rinconnetworks-com:metadata-1-0/"&gt;&lt;item&gt;&lt;r:streamContent&gt;TYPE=SNG|TITLE Couleurs|ARTIST M83|ALBUM Saturdays = Youth&lt;/r:streamContent&gt;&lt;/item&gt;&lt;/DIDL-Lite&gt;</TrackMetaData></r>"#,
            "<r><CurrentTransportState>PLAYING</CurrentTransportState></r>", "<r/>", "192.168.8.11").unwrap();
        assert_eq!(p.title, "Couleurs"); assert_eq!(p.artist, "M83"); assert_eq!(p.album, "Saturdays = Youth");
    }
}
