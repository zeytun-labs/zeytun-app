// src-tauri/src/adapters/helper_client.rs
//
// Client for the macOS privileged helper: `zeytun-core helper`, a launchd
// daemon that owns the root core (see docs/macos-privileged-core.md).
//
// The protocol is one JSON object per line in each direction. The helper
// binds the core it starts to the connection that sent `start`, and stops it
// when that connection closes. So `HelperSession` keeps one connection for
// the app's lifetime: if the app quits or crashes, the socket closes and the
// root core goes with it, the same guarantee the unprivileged path gets from
// its watchdog.

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

use serde::Deserialize;
use serde_json::{json, Value};

/// Must match `helperProtocolVersion` in zeytun-core's cmd_helper.go.
pub const HELPER_PROTOCOL_VERSION: u32 = 1;

/// `stop` waits up to 3s for SIGTERM before SIGKILL, and `start` stops the
/// previous core first, so allow comfortably more than that.
const HELPER_IO_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Default, Deserialize)]
pub struct HelperStatus {
    pub ok: bool,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub protocol: u32,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub output: Vec<String>,
    #[serde(default)]
    pub last_exit: Option<String>,
}

struct Connection {
    writer: UnixStream,
    reader: BufReader<UnixStream>,
}

impl Connection {
    fn open(socket: &Path) -> Result<Self, String> {
        let stream = UnixStream::connect(socket)
            .map_err(|e| format!("cannot reach the Zeytun helper: {e}"))?;
        stream
            .set_read_timeout(Some(HELPER_IO_TIMEOUT))
            .and_then(|_| stream.set_write_timeout(Some(HELPER_IO_TIMEOUT)))
            .map_err(|e| e.to_string())?;
        let reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        Ok(Self {
            writer: stream,
            reader,
        })
    }

    fn call(&mut self, request: &Value) -> Result<HelperStatus, String> {
        let mut line = serde_json::to_vec(request).map_err(|e| e.to_string())?;
        line.push(b'\n');
        self.writer
            .write_all(&line)
            .map_err(|e| format!("helper write failed: {e}"))?;
        let mut response = String::new();
        let read = self
            .reader
            .read_line(&mut response)
            .map_err(|e| format!("helper read failed: {e}"))?;
        if read == 0 {
            // The helper closes connections from a user it does not serve.
            return Err("the Zeytun helper closed the connection".into());
        }
        serde_json::from_str(&response).map_err(|e| format!("bad helper response: {e}"))
    }
}

fn hello_request() -> Value {
    json!({"op": "hello", "version": HELPER_PROTOCOL_VERSION})
}

/// One-shot handshake on a throwaway connection: true when a helper that
/// speaks our protocol answers at `socket`. Never touches the session.
pub fn probe(socket: &Path) -> bool {
    Connection::open(socket)
        .and_then(|mut conn| conn.call(&hello_request()))
        .is_ok_and(|hello| hello.ok && hello.protocol == HELPER_PROTOCOL_VERSION)
}

/// The app's long-lived connection to the helper; owns the root core.
pub struct HelperSession {
    socket: PathBuf,
    conn: Mutex<Option<Connection>>,
}

impl HelperSession {
    pub fn new(socket: PathBuf) -> Self {
        Self {
            socket,
            conn: Mutex::new(None),
        }
    }

    /// Send one request, connecting (and handshaking) first if needed. A
    /// broken connection is dropped, not retried: the helper has already
    /// stopped the core it owned, and the caller must see that.
    fn call(&self, request: Value) -> Result<HelperStatus, String> {
        let mut guard = self.conn.lock().map_err(|e| e.to_string())?;
        if guard.is_none() {
            let mut conn = Connection::open(&self.socket)?;
            let hello = conn.call(&hello_request())?;
            if !hello.ok || hello.protocol != HELPER_PROTOCOL_VERSION {
                return Err(hello
                    .error
                    .unwrap_or_else(|| "the Zeytun helper is out of date".into()));
            }
            *guard = Some(conn);
        }
        let result = guard.as_mut().expect("connected above").call(&request);
        if result.is_err() {
            *guard = None;
        }
        result
    }

    /// Validate, stage and start `config` as root, replacing any core this
    /// helper runs. The config is sent as content; the helper never reads
    /// a user-owned file.
    pub fn start(&self, config: &Path) -> Result<HelperStatus, String> {
        let raw = std::fs::read(config).map_err(|e| format!("read config: {e}"))?;
        let config: Value =
            serde_json::from_slice(&raw).map_err(|e| format!("decode config: {e}"))?;
        let status = self.call(json!({"op": "start", "config": config}))?;
        if status.ok {
            Ok(status)
        } else {
            Err(status
                .error
                .unwrap_or_else(|| "the Zeytun helper refused to start the core".into()))
        }
    }

    pub fn stop(&self) -> Result<(), String> {
        let connected = self.conn.lock().map(|g| g.is_some()).unwrap_or(false);
        if !connected {
            return Ok(()); // Nothing of ours can be running without a session.
        }
        self.call(json!({"op": "stop"})).map(|_| ())
    }

    pub fn status(&self) -> Result<HelperStatus, String> {
        let connected = self.conn.lock().map(|g| g.is_some()).unwrap_or(false);
        if !connected {
            return Ok(HelperStatus {
                ok: true,
                ..HelperStatus::default()
            });
        }
        self.call(json!({"op": "status"}))
    }

    /// Drop the connection; the helper stops the core this session started.
    pub fn disconnect(&self) {
        if let Ok(mut guard) = self.conn.lock() {
            *guard = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    /// A unique scratch dir under /tmp (unix socket paths are short on macOS).
    fn scratch_dir() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = PathBuf::from(format!("/tmp/zh-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A scripted helper: answers each request line with the next canned
    /// response and records what it received.
    fn fake_helper(responses: Vec<Value>) -> (PathBuf, std::thread::JoinHandle<Vec<Value>>) {
        let dir = scratch_dir();
        let socket = dir.join("h.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let handle = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut writer = stream;
            let mut seen = Vec::new();
            for response in responses {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 {
                    break;
                }
                seen.push(serde_json::from_str(&line).unwrap());
                writeln!(writer, "{response}").unwrap();
            }
            let _ = std::fs::remove_dir_all(dir);
            seen
        });
        (socket, handle)
    }

    #[test]
    fn session_handshakes_once_then_sends_config_content() {
        let (socket, helper) = fake_helper(vec![
            json!({"ok": true, "protocol": 1}),
            json!({"ok": true, "protocol": 1, "running": true, "pid": 42}),
            json!({"ok": true, "protocol": 1, "running": false}),
        ]);
        let config = scratch_dir().join("config.json");
        std::fs::write(&config, r#"{"log":{"level":"info"}}"#).unwrap();
        let session = HelperSession::new(socket);
        let started = session.start(&config).unwrap();
        assert!(started.running);
        assert_eq!(started.pid, Some(42));
        session.stop().unwrap();
        session.disconnect();
        let seen = helper.join().unwrap();
        assert_eq!(seen[0]["op"], "hello");
        assert_eq!(seen[0]["version"], HELPER_PROTOCOL_VERSION);
        assert_eq!(seen[1]["op"], "start");
        assert_eq!(seen[1]["config"]["log"]["level"], "info");
        assert_eq!(seen[2]["op"], "stop");
    }

    #[test]
    fn refused_start_surfaces_the_helper_reason() {
        let (socket, helper) = fake_helper(vec![
            json!({"ok": true, "protocol": 1}),
            json!({"ok": false, "error": "refusing log.output", "running": false}),
        ]);
        let config = scratch_dir().join("config.json");
        std::fs::write(&config, "{}").unwrap();
        let session = HelperSession::new(socket);
        let error = session.start(&config).unwrap_err();
        assert!(error.contains("refusing log.output"), "{error}");
        session.disconnect();
        helper.join().unwrap();
    }

    #[test]
    fn protocol_mismatch_is_not_a_usable_helper() {
        let (socket, helper) = fake_helper(vec![json!({"ok": false, "protocol": 2})]);
        assert!(!probe(&socket));
        helper.join().unwrap();
    }

    #[test]
    fn no_session_means_nothing_running() {
        let session = HelperSession::new(PathBuf::from("/nonexistent/helper.sock"));
        assert!(!session.status().unwrap().running);
        assert!(session.stop().is_ok());
    }
}
