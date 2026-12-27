//! IPC xyevi для шелла/панели.
//!
//! Один Unix-сокет `$XDG_RUNTIME_DIR/xyevi.sock` (или `/tmp/xyevi.sock`):
//!   * клиент шлёт `status\n`            → получает JSON-статус;
//!   * клиент шлёт `mode canvas\n`       → WM переключает режим;
//!   * `workspace 3`, `reload`, `quit`.
//!
//! Команды доставляются в главный цикл WM через X ClientMessage (второе
//! X-соединение шлёт событие в корневое окно), чтобы разбудить `wait_for_event`.
//!
//! На не-Unix платформах — заглушки (нужны только для сборки на хосте).

use std::sync::{Arc, Mutex};

pub mod cmd {
    pub const SET_MODE: u32 = 1; // arg: 0=tiling,1=canvas,2=scroll
    pub const WORKSPACE: u32 = 2; // arg: номер
    pub const RELOAD: u32 = 3;
    pub const QUIT: u32 = 4;
    pub const FOCUS_WINDOW: u32 = 5; // arg: индекс окна в текущем воркспейсе
}

#[derive(Debug, Clone, Default)]
pub struct Status {
    pub mode: String,
    pub workspace: u32,
    pub workspaces: u32,
    pub windows: usize,
    pub focused: Option<String>,
    pub tasks: Vec<String>,
}

impl Status {
    #[cfg_attr(not(unix), allow(dead_code))]
    pub fn to_json(&self) -> String {
        fn esc(s: &str) -> String {
            s.replace('\\', "\\\\").replace('"', "\\\"")
        }
        let focused = match &self.focused {
            Some(t) => format!("\"{}\"", esc(t)),
            None => "null".to_string(),
        };
        let tasks: Vec<String> = self
            .tasks
            .iter()
            .map(|t| format!("\"{}\"", esc(t)))
            .collect();
        format!(
            "{{\"mode\":\"{}\",\"workspace\":{},\"workspaces\":{},\"windows\":{},\"focused\":{},\"tasks\":[{}]}}",
            esc(&self.mode),
            self.workspace,
            self.workspaces,
            self.windows,
            focused,
            tasks.join(",")
        )
    }
}

pub type Shared = Arc<Mutex<Status>>;

/// Путь к сокету IPC.
#[cfg_attr(not(unix), allow(dead_code))]
pub fn socket_path() -> String {
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        format!("{dir}/xyevi.sock")
    } else {
        "/tmp/xyevi.sock".to_string()
    }
}

/// Разобрать текстовую команду в (код, аргумент).
#[cfg_attr(not(unix), allow(dead_code))]
pub fn parse_command(line: &str) -> Option<(u32, u32)> {
    let mut it = line.split_whitespace();
    match it.next()? {
        "status" => None,
        "mode" => {
            let a = match it.next()? {
                "tiling" => 0,
                "canvas" => 1,
                "scroll" => 2,
                _ => return None,
            };
            Some((cmd::SET_MODE, a))
        }
        "workspace" => Some((cmd::WORKSPACE, it.next()?.parse().ok()?)),
        "focus" => Some((cmd::FOCUS_WINDOW, it.next()?.parse().ok()?)),
        "reload" => Some((cmd::RELOAD, 0)),
        "quit" => Some((cmd::QUIT, 0)),
        _ => None,
    }
}

#[cfg(unix)]
pub fn spawn_ipc(status: Shared, cmd_atom: u32, root: u32) {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ClientMessageEvent, EventMask};
    use x11rb::protocol::xproto::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;

    let path = socket_path();
    let _ = std::fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("xyevi: IPC недоступен: {e}");
            return;
        }
    };
    // Отдельное X-соединение для отправки ClientMessage в главный цикл.
    let cmd_conn = RustConnection::connect(None).ok();

    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = match stream {
                Ok(s) => s,
                Err(_) => continue,
            };
            let mut line = String::new();
            {
                let mut rd = BufReader::new(&s);
                let _ = rd.read_line(&mut line);
            }
            let line = line.trim();
            if let Some((code, arg)) = parse_command(line) {
                if let Some((conn, _screen)) = &cmd_conn {
                    let ev = ClientMessageEvent::new(32, root, cmd_atom, [code, arg, 0, 0, 0]);
                    let _ = conn.send_event(
                        false,
                        root,
                        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                        ev,
                    );
                    let _ = conn.flush();
                }
            }
            let json = status.lock().map(|g| g.to_json()).unwrap_or_default();
            let _ = s.write_all(json.as_bytes());
            let _ = s.flush();
        }
    });
}

#[cfg(not(unix))]
pub fn spawn_ipc(_status: Shared, _cmd_atom: u32, _root: u32) {
    // На хосте (Windows) сервер не нужен — только для type-check/сборки.
}
