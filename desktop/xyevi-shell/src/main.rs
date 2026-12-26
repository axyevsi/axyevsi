//! xyevi-shell — панель и графические настройки для axyevsi.
//!
//! Режимы запуска:
//!   * `xyevi-shell`            — верхняя панель (по умолчанию);
//!   * `xyevi-shell panel`      — то же;
//!   * `xyevi-shell settings`   — окно настроек (все параметры окон + система).
//!
//! Данные панели берутся из системы (`sysinfo`) и из xyevi по IPC-сокету.
//! Кнопки настроек переключают режим WM и сохраняют конфиг через IPC.

mod sysinfo;

use anyhow::Result;
use slint::ComponentHandle;
use std::time::Duration;

slint::include_modules!();

fn main() -> Result<()> {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "settings" | "settings-gui" => run_settings(),
        _ => run_panel(),
    }
}

// ---------------- IPC-клиент к xyevi ----------------

#[cfg(unix)]
fn ipc(cmd: &str) -> Option<String> {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    let path = std::env::var("XDG_RUNTIME_DIR")
        .map(|d| format!("{d}/xyevi.sock"))
        .unwrap_or_else(|_| "/tmp/xyevi.sock".to_string());
    let mut s = UnixStream::connect(path).ok()?;
    s.write_all(cmd.as_bytes()).ok()?;
    s.write_all(b"\n").ok()?;
    let mut buf = String::new();
    s.read_to_string(&mut buf).ok()?;
    Some(buf)
}

#[cfg(not(unix))]
fn ipc(_cmd: &str) -> Option<String> {
    None
}

/// Достать значение поля из простого JSON-статуса.
fn json_field(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\":");
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    let rest = rest.trim_start();
    if rest.starts_with('"') {
        let end = rest[1..].find('"')? + 1;
        Some(rest[1..end].to_string())
    } else {
        let end = rest.find(|c| c == ',' || c == '}').unwrap_or(rest.len());
        Some(rest[..end].trim().to_string())
    }
}

// ---------------- панель ----------------

fn run_panel() -> Result<()> {
    let ui = Panel::new()?;

    // Начальная заливка.
    refresh_panel(&ui);

    // Таймер: обновляем часы/индикаторы раз в секунду.
    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(1000),
        move || {
            if let Some(ui) = weak.upgrade() {
                refresh_panel(&ui);
            }
        },
    );

    ui.run()?;
    Ok(())
}

fn refresh_panel(ui: &Panel) {
    ui.set_clock(slint::SharedString::from(sysinfo::clock()));

    // Батарея.
    if let Some(b) = sysinfo::battery() {
        ui.set_battery(slint::SharedString::from(format!("▮{b}%")));
    } else {
        ui.set_battery(slint::SharedString::from(""));
    }

    // Сеть.
    let (iface, online) = sysinfo::network();
    let icon = match iface.get(..2) {
        Some("wl") => "▂▄▆",
        Some("en") => "▮",
        _ => "✕",
    };
    ui.set_net(slint::SharedString::from(if online {
        format!("{icon} {iface}")
    } else {
        "✕ offline".to_string()
    }));

    // Громкость.
    let (vol, muted) = sysinfo::volume();
    ui.set_volume(slint::SharedString::from(if muted {
        "⯀".to_string()
    } else {
        format!("◂{vol}%")
    }));

    // Раскладка.
    ui.set_lang(slint::SharedString::from(sysinfo::layout()));

    // Статус WM по IPC (режим/воркспейс/заголовок).
    if let Some(json) = ipc("status") {
        if let Some(mode) = json_field(&json, "mode") {
            ui.set_mode(slint::SharedString::from(mode));
        }
        if let Some(ws) = json_field(&json, "workspace").and_then(|v| v.parse::<i32>().ok()) {
            ui.set_workspace(ws);
        }
        if let Some(wsc) = json_field(&json, "workspaces").and_then(|v| v.parse::<i32>().ok()) {
            let list: Vec<i32> = (1..=wsc).collect();
            ui.set_ws_list(slint::ModelRc::from(
                std::rc::Rc::new(slint::VecModel::from(list)),
            ));
        }
        if let Some(t) = json_field(&json, "focused") {
            if t != "null" {
                ui.set_title_text(slint::SharedString::from(t));
            } else {
                ui.set_title_text(slint::SharedString::from(""));
            }
        }
    }
}

// ---------------- настройки ----------------

fn run_settings() -> Result<()> {
    let ui = SettingsWindow::new()?;
    let s = ui.global::<Settings>();

    // Подтянуть текущий статус WM (режим/воркспейсы).
    let mut status = None;
    if let Some(json) = ipc("status") {
        if let Some(mode) = json_field(&json, "mode") {
            s.set_mode(slint::SharedString::from(mode));
        }
        if let Some(wsc) = json_field(&json, "workspaces").and_then(|v| v.parse::<i32>().ok()) {
            s.set_workspaces(wsc);
        }
        status = Some(json);
    }
    let _ = status;

    // Переключение режима — сразу в живой WM.
    s.on_set_mode(|mode| {
        let m = mode.to_string();
        let _ = ipc(&format!("mode {m}"));
    });

    // Сохранение: записываем config.kdl и просим WM перечитать.
    s.on_save({
        let ui_weak = ui.as_weak();
        move || {
            if let Some(ui) = ui_weak.upgrade() {
                let s = ui.global::<Settings>();
                let kdl = build_kdl(&s);
                if let Some(path) = config_path() {
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = std::fs::write(&path, kdl);
                }
            }
            let _ = ipc("reload");
        }
    });

    // Сброс — перечитать конфиг из файла и перерисовать поля.
    s.on_reset({
        let ui_weak = ui.as_weak();
        move || {
            let _ = ipc("reload");
            if let Some(ui) = ui_weak.upgrade() {
                let g = ui.global::<Settings>();
                g.set_gaps_inner(8);
                g.set_gaps_outer(12);
                g.set_border_width(2);
                g.set_master_percent(60.0);
                g.set_smart_gaps(true);
            }
        }
    });

    s.on_close(|| {
        let _ = slint::quit_event_loop();
    });

    s.on_toggle_mute({
        // Само состояние `muted` уже переключено чекбоксом через привязку; здесь — только команда звука.
        move || {
            // Переключаем mute через wpctl на Linux.
            #[cfg(target_os = "linux")]
            {
                let _ = std::process::Command::new("wpctl")
                    .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
                    .status();
            }
        }
    });

    s.on_check_updates(|| {
        #[cfg(target_os = "linux")]
        {
            let _ = std::process::Command::new("sh")
                .arg("-c")
                .arg("axy sync && axy check 2>&1 | notify-send -i axyevsi 'axyevsi' \"$(cat)\" &")
                .spawn();
        }
    });

    ui.run()?;
    Ok(())
}

/// Путь к конфигу xyevi.
fn config_path() -> Option<std::path::PathBuf> {
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            std::path::PathBuf::from(home).join(".config")
        });
    Some(base.join("xyevi").join("config.kdl"))
}

/// Собрать текст config.kdl из значений Settings-глобали.
fn build_kdl(s: &Settings) -> String {
    let mut out = String::new();
    out.push_str("// Сгенерировано xyevi-shell (Настройки).\n\n");
    out.push_str(&format!("mode \"{}\"\n\n", s.get_mode()));
    out.push_str("gaps {\n");
    out.push_str(&format!("    inner {}\n", s.get_gaps_inner()));
    out.push_str(&format!("    outer {}\n", s.get_gaps_outer()));
    out.push_str("}\n\n");
    out.push_str("border {\n");
    out.push_str(&format!("    width {}\n", s.get_border_width()));
    out.push_str(&format!("    active \"{}\"\n", s.get_border_active()));
    out.push_str(&format!("    inactive \"{}\"\n", s.get_border_inactive()));
    out.push_str("}\n\n");
    out.push_str("layout {\n");
    out.push_str(&format!("    master_factor {:.2}\n", s.get_master_percent() / 100.0));
    out.push_str(&format!("    smart_gaps {}\n", s.get_smart_gaps()));
    out.push_str("}\n\n");
    out.push_str(&format!("workspaces {}\n\n", s.get_workspaces()));
    // Кейбинды оставляем дефолтными (правятся вручную в файле).
    out
}
