use std::{net::{IpAddr, SocketAddr}, path::PathBuf, sync::{Arc, Mutex}, thread::JoinHandle, time::Duration};
use axum::{extract::{ws::{Message, WebSocket, WebSocketUpgrade}, ConnectInfo, State}, http::{header, HeaderMap, StatusCode}, response::{IntoResponse, Response}, routing::get, Router};
use serde::{Deserialize, Serialize};
use tokio::sync::{oneshot, Semaphore};

const PORT: u16 = 7421;
#[derive(Clone, Serialize)]
pub struct PairingLink { url: String, qr_svg: String }
#[derive(Default, Serialize)]
pub struct Status { enabled: bool, connected: bool, links: Vec<PairingLink> }
#[derive(Deserialize, Serialize)]
#[serde(default)]
struct Preferences { enabled: bool }
impl Default for Preferences { fn default() -> Self { Self { enabled: true } } }
struct ControlState { server: Option<Server>, preferences: Option<PathBuf>, port: u16 }
impl Default for ControlState {
    fn default() -> Self { Self { server:None, preferences:None, port:PORT } }
}
#[derive(Default)]
pub struct RemoteControl(Mutex<ControlState>);
struct Server { shared: Arc<Session>, shutdown: Option<oneshot::Sender<()>>, thread: Option<JoinHandle<()>> }
impl Drop for Server {
    fn drop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() { let _ = shutdown.send(()); }
        if let Some(thread) = self.thread.take() { let _ = thread.join(); }
    }
}
struct Session { port: u16, controller: Arc<Semaphore> }
fn valid_origin(origin: &str, host: &str) -> bool { origin == format!("http://{host}") }
fn local_peer(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(ip) if ip.is_private() || ip.is_loopback() || ip.is_link_local())
}
fn local_addresses() -> Vec<IpAddr> {
    let mut addresses: Vec<_> = if_addrs::get_if_addrs().unwrap_or_default().into_iter()
        .map(|interface| interface.ip()).filter(|ip| local_peer(*ip) && !ip.is_loopback()).collect();
    addresses.sort(); addresses.dedup(); addresses
}
fn local_host(host: &str, port: u16) -> bool {
    let Ok(address) = host.parse::<SocketAddr>() else { return false; };
    address.port() == port && local_peer(address.ip())
        && (address.ip().is_loopback() || local_addresses().contains(&address.ip()))
}
fn links(port: u16, addresses: Vec<IpAddr>) -> Vec<PairingLink> {
    addresses.into_iter().filter_map(|ip| {
        let url = format!("http://{ip}:{port}/");
        let qr_svg = qrcode::QrCode::new(url.as_bytes()).ok()?
            .render::<qrcode::render::svg::Color>().min_dimensions(220,220).build();
        Some(PairingLink { url, qr_svg })
    }).collect()
}
impl ControlState {
    fn remember(&self, enabled: bool) -> Result<(), String> {
        if let Some(path) = &self.preferences { crate::write_json(path, &Preferences { enabled })?; }
        Ok(())
    }
    fn status(&mut self) -> Status {
        if self.server.as_ref().is_some_and(|s| s.thread.as_ref().is_some_and(|t| t.is_finished())) { self.server.take(); }
        self.server.as_ref().map(|s| Status { enabled: true, connected: s.shared.controller.available_permits() == 0,
            links: links(s.shared.port,local_addresses()) }).unwrap_or_default()
    }
}
impl RemoteControl {
    pub fn initialize(&self, preferences: PathBuf) -> Result<(), String> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).preferences = Some(preferences.clone());
        let enabled = crate::read_json::<Preferences>(&preferences)?.enabled;
        if enabled { self.start()?; }
        Ok(())
    }
    fn status(&self) -> Status { self.0.lock().unwrap_or_else(|e| e.into_inner()).status() }
    fn stop(&self) -> Result<Status, String> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.remember(false)?; state.server.take(); Ok(Status::default())
    }
    fn start(&self) -> Result<Status, String> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.status(); // Clean up a stopped server before retrying.
        state.remember(true)?;
        if state.server.is_none() { state.server = Some(Server::start(state.port)?); }
        Ok(state.status())
    }
}
#[tauri::command]
pub fn remote_control_status(state: tauri::State<'_, RemoteControl>) -> Status { state.status() }
#[tauri::command]
pub fn remote_control_start(state: tauri::State<'_, RemoteControl>) -> Result<Status, String> { state.start() }
#[tauri::command]
pub fn remote_control_stop(state: tauri::State<'_, RemoteControl>) -> Result<Status, String> { state.stop() }
impl Server {
    fn start(port: u16) -> Result<Self, String> {
        // Bind before Wi-Fi is ready; discover current hosts and links when requested.
        let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED,port))
            .map_err(|e| format!("No se pudo abrir el control en el puerto {port}: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let shared = Arc::new(Session { port, controller: Arc::new(Semaphore::new(1)) });
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        let (shutdown, stopped) = oneshot::channel();
        let session = shared.clone();
        let thread = std::thread::Builder::new().name("phone-control".into()).spawn(move || {
            runtime.block_on(async move {
                let Ok(listener) = tokio::net::TcpListener::from_std(listener) else { return; };
                let app = Router::new().route("/",get(|| async { asset("text/html; charset=utf-8",include_str!("remote/index.html")) }))
                    .route("/control.mjs",get(|| async { asset("text/javascript; charset=utf-8",include_str!("remote/control.mjs")) }))
                    .route("/gestures.mjs",get(|| async { asset("text/javascript; charset=utf-8",include_str!("remote/gestures.mjs")) }))
                    .route("/queue.mjs",get(|| async { asset("text/javascript; charset=utf-8",include_str!("remote/queue.mjs")) }))
                    .route("/ws",get(upgrade)).with_state(session.clone())
                    .layer(axum::middleware::from_fn_with_state(session, local_request));
                // Drop this dedicated runtime on stop to close upgraded sockets too.
                tokio::select! {
                    _ = axum::serve(listener,app.into_make_service_with_connect_info::<SocketAddr>()) => {},
                    _ = stopped => {},
                }
            });
        }).map_err(|e| e.to_string())?;
        Ok(Self { shared, shutdown: Some(shutdown), thread: Some(thread) })
    }
}
async fn local_request(State(session): State<Arc<Session>>, request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let peer = request.extensions().get::<ConnectInfo<SocketAddr>>().map(|p| p.0.ip());
    let host = request.headers().get(header::HOST).and_then(|v| v.to_str().ok());
    if !peer.is_some_and(local_peer) || !host.is_some_and(|h| local_host(h,session.port)) { return StatusCode::FORBIDDEN.into_response(); }
    next.run(request).await
}
fn asset(content_type: &'static str, body: &'static str) -> Response {
    ([(header::CONTENT_TYPE,content_type), (header::CACHE_CONTROL,"no-store"),
      (header::REFERRER_POLICY,"no-referrer"), (header::X_CONTENT_TYPE_OPTIONS,"nosniff"),
      (header::CONTENT_SECURITY_POLICY,"default-src 'self'; script-src 'self'; style-src 'unsafe-inline'; connect-src 'self' ws:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")],body).into_response()
}
async fn upgrade(State(session): State<Arc<Session>>, headers: HeaderMap, ws: WebSocketUpgrade) -> Response {
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or_default();
    if !headers.get(header::ORIGIN).and_then(|o| o.to_str().ok()).is_some_and(|o| valid_origin(o,host)) { return StatusCode::FORBIDDEN.into_response(); }
    ws.max_message_size(4096).max_frame_size(4096).on_upgrade(move |socket| control_socket(socket,session))
}
async fn reply(socket: &mut WebSocket, value: serde_json::Value) -> bool {
    socket.send(Message::Text(value.to_string().into())).await.is_ok()
}
async fn control_socket(mut socket: WebSocket, session: Arc<Session>) {
    let Ok(_controller) = session.controller.clone().try_acquire_owned() else {
        let _ = reply(&mut socket,serde_json::json!({"error":"Ya hay otro teléfono conectado. Cierra su página y reintenta."})).await; return;
    };
    if !reply(&mut socket,serde_json::json!({"ready":true})).await { return; }
    loop {
        let incoming = tokio::time::timeout(Duration::from_secs(25), socket.recv()).await;
        let text = match incoming {
            Ok(Some(Ok(Message::Text(text)))) => text,
            Ok(Some(Ok(Message::Ping(_)|Message::Pong(_)))) => continue,
            _ => break,
        };
        let result = if text == r#"{"type":"ping"}"# { Ok(()) }
            else { crate::remote_input::decode(&text).and_then(crate::remote_input::send) };
        let value = match result { Ok(()) => serde_json::json!({"ok":true}), Err(error) => serde_json::json!({"error":error}) };
        let failed = value.get("error").is_some();
        if !reply(&mut socket,value).await || failed { break; }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn connect(server: &Server) -> tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>> {
        use tungstenite::client::IntoClientRequest;
        let host = format!("127.0.0.1:{}",server.shared.port);
        let mut request = format!("ws://{host}/ws").into_client_request().unwrap();
        request.headers_mut().insert("Origin", format!("http://{host}").parse().unwrap());
        let mut socket = tungstenite::connect(request).unwrap().0;
        if let tungstenite::stream::MaybeTlsStream::Plain(stream) = socket.get_mut() { stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap(); }
        socket
    }
    #[test]
    fn phone_connects_without_a_code_or_qr() {
        let server = Server::start(0).unwrap(); let mut socket = connect(&server);
        assert_eq!(socket.read().unwrap().into_text().unwrap(),r#"{"ready":true}"#);
        let urls = links(server.shared.port,vec!["127.0.0.1".parse().unwrap()]); assert!(!urls[0].url.contains('#'));
        socket.send(tungstenite::Message::text(r#"{"type":"ping"}"#)).unwrap();
        assert_eq!(socket.read().unwrap().into_text().unwrap(),r#"{"ok":true}"#);
    }
    #[test]
    fn accepts_only_exact_local_page_origins() {
        assert!(valid_origin("http://192.168.1.20:7421","192.168.1.20:7421"));
        for origin in ["null","https://evil.test","http://192.168.1.20:7421.evil.test","http://192.168.1.20:7422"] { assert!(!valid_origin(origin,"192.168.1.20:7421")); }
        assert!(local_host("127.0.0.1:7421",7421));
        for host in ["evil.test:7421","8.8.8.8:7421","127.0.0.1:9999","192.0.2.1:7421"] { assert!(!local_host(host,7421)); }
    }
    #[test]
    fn only_allows_private_or_loopback_clients() {
        for ip in ["127.0.0.1","192.168.1.50","10.0.0.4","172.16.2.3","169.254.1.2"] { assert!(local_peer(ip.parse().unwrap())); }
        for ip in ["8.8.8.8","172.32.0.1","0.0.0.0","224.0.0.1","::1"] { assert!(!local_peer(ip.parse().unwrap())); }
    }
    #[test]
    fn starts_automatically_uses_stable_port_and_remembers_disable_across_restarts() {
        // Never bind the running cabinet's production port during tests.
        let port = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST,0)).unwrap().local_addr().unwrap().port();
        let make_control = || RemoteControl(Mutex::new(ControlState { port, ..Default::default() }));
        let folder = std::env::temp_dir().join(format!("phone-prefs-{}",std::process::id())); std::fs::create_dir_all(&folder).unwrap();
        let preferences = folder.join("remote.json"); let _ = std::fs::remove_file(&preferences);
        let control = make_control(); control.initialize(preferences.clone()).unwrap(); assert!(control.status().enabled);
        assert_eq!(control.0.lock().unwrap().server.as_ref().unwrap().shared.port,port);
        assert_eq!(links(7421,vec!["192.168.1.20".parse().unwrap()])[0].url,"http://192.168.1.20:7421/");
        drop(control);
        let restarted = make_control(); restarted.initialize(preferences.clone()).unwrap(); assert!(restarted.status().enabled);
        assert!(!restarted.stop().unwrap().enabled); drop(restarted);
        let disabled = make_control(); disabled.initialize(preferences.clone()).unwrap(); assert!(!disabled.status().enabled);
        assert!(disabled.start().unwrap().enabled); assert!(!disabled.stop().unwrap().enabled); drop(disabled);
        std::fs::remove_file(&preferences).unwrap(); std::fs::remove_dir(&folder).unwrap();
    }
    #[test]
    fn occupied_fixed_port_reports_error_instead_of_changing_the_saved_url() {
        let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED,0)).unwrap();
        assert!(Server::start(listener.local_addr().unwrap().port()).is_err());
    }
    #[test]
    fn serves_page_without_cache_and_blocks_foreign_hosts_and_origins() {
        use tungstenite::client::IntoClientRequest;
        let server = Server::start(0).unwrap(); let host = format!("127.0.0.1:{}",server.shared.port);
        let client = reqwest::blocking::Client::new(); let page = client.get(format!("http://{host}/")).send().unwrap();
        assert_eq!(page.status(),200); assert_eq!(page.headers()["cache-control"],"no-store"); assert!(page.text().unwrap().contains("Touchpad"));
        assert_eq!(client.get(format!("http://{host}/")).header("Host","evil.test").send().unwrap().status(),403);
        let mut request = format!("ws://{host}/ws").into_client_request().unwrap(); request.headers_mut().insert("Origin","http://evil.test".parse().unwrap());
        assert!(matches!(tungstenite::connect(request),Err(tungstenite::Error::Http(r)) if r.status()==403));
    }
    #[test]
    fn limits_controllers_and_rejects_invalid_input() {
        let server = Server::start(0).unwrap(); let mut first = connect(&server);
        assert_eq!(first.read().unwrap().into_text().unwrap(),r#"{"ready":true}"#);
        let mut second = connect(&server); assert!(second.read().unwrap().into_text().unwrap().contains("otro teléfono"));
        first.send(tungstenite::Message::text(r#"{"type":"key","key":"Win"}"#)).unwrap(); assert!(first.read().unwrap().into_text().unwrap().contains("error"));
    }
    #[test]
    fn stopping_closes_active_sockets_and_same_url_works_after_restart() {
        let server = Server::start(0).unwrap(); let port = server.shared.port; let mut socket = connect(&server);
        assert!(socket.read().unwrap().into_text().unwrap().contains("ready"));
        let state = RemoteControl(Mutex::new(ControlState { server:Some(server),preferences:None,..Default::default() })); assert!(state.status().connected);
        assert!(!state.stop().unwrap().enabled); assert!(socket.read().is_err());
        let restarted = Server::start(port).unwrap(); let mut socket = connect(&restarted); assert!(socket.read().unwrap().into_text().unwrap().contains("ready"));
    }
}
