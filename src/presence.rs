use std::io::{Read, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::{json, Value};

const TICK: Duration = Duration::from_millis(250);
const RETRY_EVERY: Duration = Duration::from_secs(15);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const SITE_URL: &str = "https://zipto.pw";
const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;
const MAX_FRAME: u32 = 64 * 1024;

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClientPresence {
    pub details: Option<String>,
    pub state: Option<String>,
    pub room_id: Option<i64>,
    pub user_count: Option<u32>,
    pub max_users: Option<u32>,
    pub event: Option<String>,
}

pub enum Update {
    Page(String),
    Client(Option<ClientPresence>),
    Enabled(bool),
}

pub type JoinHandler = Box<dyn Fn(String) + Send>;

#[derive(Clone)]
pub struct Presence {
    tx: Option<Sender<Update>>,
}

impl Presence {
    pub fn start(client_id: Option<String>, enabled: bool, on_join: JoinHandler) -> Self {
        let Some(client_id) = client_id.filter(|id| id.chars().all(|c| c.is_ascii_digit()) && !id.is_empty()) else {
            eprintln!("discord presence off: no valid client id");
            return Self { tx: None };
        };
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("discord-presence".into())
            .spawn(move || run(client_id, enabled, rx, on_join))
            .expect("spawn presence thread");
        Self { tx: Some(tx) }
    }

    pub fn send(&self, update: Update) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(update);
        }
    }
}

#[derive(Default, PartialEq, Clone, Debug)]
struct Party {
    room_id: i64,
    size: Option<(u32, u32)>,
    invite: bool,
}

#[derive(Default, PartialEq, Clone, Debug)]
struct View {
    details: String,
    state: Option<String>,
    party: Option<Party>,
}

struct State {
    page: String,
    client: Option<ClientPresence>,
}

impl State {
    fn view(&self) -> View {
        let in_hotel = self.page == "/client" || self.page.starts_with("/room/");
        if !in_hotel {
            return View {
                details: "Browsing the website".into(),
                state: page_label(&self.page),
                party: None,
            };
        }
        let client = self.client.clone().unwrap_or_default();
        let at_event = clean(client.event.clone()).is_some();
        let party = client.room_id.filter(|id| *id > 0).map(|room_id| Party {
            invite: at_event,
            room_id,
            size: match (client.user_count, client.max_users) {
                (Some(count), Some(max)) if max > 0 => Some((count.clamp(1, max), max)),
                _ => None,
            },
        });
        let details = match clean(client.event) {
            Some(event) => format!("At event: {event}"),
            None => clean(client.details).unwrap_or_else(|| "In the hotel".into()),
        };
        let state = clean(client.state).or_else(|| party.as_ref().map(|_| "In a room".into()));
        View {
            details: clean(Some(details)).unwrap_or_else(|| "In the hotel".into()),
            state,
            party,
        }
    }
}

fn clean(text: Option<String>) -> Option<String> {
    let text = text?.trim().to_string();
    if text.chars().count() < 2 {
        return None;
    }
    Some(text.chars().take(128).collect())
}

fn page_label(path: &str) -> Option<String> {
    let first = path.trim_matches('/').split('/').next().unwrap_or("");
    if first.is_empty() {
        return Some("Home".into());
    }
    let words: Vec<String> = first
        .split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        })
        .collect();
    clean(Some(words.join(" ")))
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn activity_json(view: &View, started: i64) -> Value {
    let mut activity = json!({
        "details": view.details,
        "timestamps": { "start": started },
        "assets": { "large_image": "logo", "large_text": "Zipto" },
        "instance": false,
    });
    if let Some(state) = &view.state {
        activity["state"] = json!(state);
    }
    match &view.party {
        Some(party) => {
            let mut party_json = json!({ "id": format!("zipto-room-{}", party.room_id) });
            if let Some((count, max)) = party.size {
                party_json["size"] = json!([count, max]);
            }
            activity["party"] = party_json;
            if party.invite {
                activity["secrets"] = json!({ "join": format!("room:{}", party.room_id) });
                return activity;
            }
            activity["buttons"] = json!([
                { "label": "Visit room", "url": format!("{SITE_URL}/room/{}", party.room_id) },
                { "label": "Play Zipto", "url": SITE_URL },
            ]);
        }
        None => {
            activity["buttons"] = json!([{ "label": "Play Zipto", "url": SITE_URL }]);
        }
    }
    activity
}

#[cfg(windows)]
type Pipe = std::fs::File;

#[cfg(unix)]
type Pipe = std::os::unix::net::UnixStream;

#[cfg(windows)]
fn open_pipe() -> Option<Pipe> {
    (0..10).find_map(|i| {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!(r"\\.\pipe\discord-ipc-{i}"))
            .ok()
    })
}

#[cfg(unix)]
fn open_pipe() -> Option<Pipe> {
    const SUBDIRS: [&str; 4] = ["", "app/com.discordapp.Discord", "snap.discord", ".flatpak/dev.vencord.Vesktop/xdg-run"];
    let mut bases: Vec<String> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .filter_map(|key| std::env::var(key).ok())
        .filter(|dir| !dir.is_empty())
        .collect();
    bases.push("/tmp".into());
    for base in &bases {
        for sub in SUBDIRS {
            let dir = std::path::Path::new(base).join(sub);
            for i in 0..10 {
                if let Ok(stream) = Pipe::connect(dir.join(format!("discord-ipc-{i}"))) {
                    return Some(stream);
                }
            }
        }
    }
    None
}

struct Ipc {
    pipe: Pipe,
    nonce: u64,
}

impl Ipc {
    fn connect(client_id: &str) -> Option<Self> {
        let pipe = open_pipe()?;
        #[cfg(unix)]
        pipe.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
        let mut ipc = Self { pipe, nonce: 0 };
        ipc.write(OP_HANDSHAKE, &json!({ "v": 1, "client_id": client_id })).ok()?;
        let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
        loop {
            if Instant::now() > deadline {
                return None;
            }
            match ipc.poll() {
                Ok(Some((OP_FRAME, frame))) if frame["evt"] == "READY" => break,
                Ok(Some((OP_CLOSE, _))) | Err(_) => return None,
                _ => thread::sleep(Duration::from_millis(50)),
            }
        }
        ipc.command("SUBSCRIBE", json!({}), Some("ACTIVITY_JOIN")).ok()?;
        Some(ipc)
    }

    fn write(&mut self, op: u32, payload: &Value) -> std::io::Result<()> {
        let body = serde_json::to_vec(payload)?;
        let mut frame = Vec::with_capacity(8 + body.len());
        frame.extend_from_slice(&op.to_le_bytes());
        frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
        frame.extend_from_slice(&body);
        self.pipe.write_all(&frame)
    }

    fn command(&mut self, cmd: &str, args: Value, evt: Option<&str>) -> std::io::Result<()> {
        self.nonce += 1;
        let mut payload = json!({ "cmd": cmd, "args": args, "nonce": self.nonce.to_string() });
        if let Some(evt) = evt {
            payload["evt"] = json!(evt);
        }
        self.write(OP_FRAME, &payload)
    }

    fn set_activity(&mut self, activity: Option<Value>) -> std::io::Result<()> {
        let mut args = json!({ "pid": std::process::id() });
        if let Some(activity) = activity {
            args["activity"] = activity;
        }
        self.command("SET_ACTIVITY", args, None)
    }

    fn poll(&mut self) -> std::io::Result<Option<(u32, Value)>> {
        if available(&self.pipe)? < 8 {
            return Ok(None);
        }
        let mut header = [0u8; 8];
        self.pipe.read_exact(&mut header)?;
        let op = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        if len > MAX_FRAME {
            return Err(std::io::Error::other("frame too large"));
        }
        let mut body = vec![0u8; len as usize];
        self.pipe.read_exact(&mut body)?;
        let value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        if op == OP_PING {
            self.write(OP_PONG, &value)?;
        }
        Ok(Some((op, value)))
    }
}

#[cfg(windows)]
fn available(pipe: &Pipe) -> std::io::Result<u32> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Pipes::PeekNamedPipe;

    let mut bytes = 0u32;
    let ok = unsafe {
        PeekNamedPipe(
            pipe.as_raw_handle(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            &mut bytes,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(bytes)
}

#[cfg(unix)]
fn available(pipe: &Pipe) -> std::io::Result<u32> {
    use std::os::fd::AsRawFd;

    let mut header = [0u8; 8];
    let peeked = unsafe {
        libc::recv(
            pipe.as_raw_fd(),
            header.as_mut_ptr().cast(),
            header.len(),
            libc::MSG_PEEK | libc::MSG_DONTWAIT,
        )
    };
    match peeked {
        0 => Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof)),
        n if n > 0 => Ok(n as u32),
        _ => {
            let error = std::io::Error::last_os_error();
            match error.kind() {
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted => Ok(0),
                _ => Err(error),
            }
        }
    }
}

fn join_secret(frame: &Value) -> Option<String> {
    if frame["evt"] != "ACTIVITY_JOIN" {
        return None;
    }
    frame["data"]["secret"].as_str().map(String::from)
}

fn run(client_id: String, mut enabled: bool, rx: Receiver<Update>, on_join: JoinHandler) {
    let started = now_secs();
    let mut state = State { page: "/".into(), client: None };
    let mut ipc: Option<Ipc> = None;
    let mut shown: Option<Option<View>> = None;
    let mut next_try = Instant::now();

    loop {
        match rx.recv_timeout(TICK) {
            Ok(Update::Page(path)) => state.page = path,
            Ok(Update::Client(presence)) => state.client = presence,
            Ok(Update::Enabled(on)) => enabled = on,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        if ipc.is_none() && Instant::now() >= next_try {
            next_try = Instant::now() + RETRY_EVERY;
            ipc = Ipc::connect(&client_id);
            #[cfg(debug_assertions)]
            eprintln!("discord ipc connected: {}", ipc.is_some());
            shown = None;
        }

        let Some(conn) = ipc.as_mut() else { continue };
        let mut failed = false;

        loop {
            match conn.poll() {
                Ok(Some((OP_FRAME, frame))) => {
                    #[cfg(debug_assertions)]
                    if frame["evt"] == "ERROR" || frame["evt"] == "ACTIVITY_JOIN" {
                        eprintln!("discord frame: {frame}");
                    }
                    if let Some(secret) = join_secret(&frame) {
                        on_join(secret);
                    }
                }
                Ok(Some((OP_CLOSE, _))) | Err(_) => {
                    failed = true;
                    break;
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
            }
        }

        let want = enabled.then(|| state.view());
        if !failed && shown.as_ref() != Some(&want) {
            let result = conn.set_activity(want.as_ref().map(|v| activity_json(v, started)));
            #[cfg(debug_assertions)]
            eprintln!("activity: {want:?} -> {}", result.is_ok());
            match result {
                Ok(()) => shown = Some(want),
                Err(_) => failed = true,
            }
        }

        if failed {
            ipc = None;
            shown = None;
        }
    }

    if let Some(mut conn) = ipc {
        let _ = conn.set_activity(None);
    }
}
