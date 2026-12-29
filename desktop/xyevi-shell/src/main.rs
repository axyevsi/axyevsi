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
        "launcher" => run_launcher(),
        "dock" => run_dock(),
        "sidebar" => run_sidebar(),
        "power" => run_power(),
        "hotkeys" => run_hotkeys(),
        "info" => run_info(),
        "wallpaper" => run_wallpaper(),
        "demo" => run_demo(),
        "demo2" => run_demo2(),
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

/// Достать массив строк из простого JSON: `"tasks":["a","b"]`.
fn json_string_array(json: &str, key: &str) -> Vec<String> {
    let pat = format!("\"{key}\":[");
    let Some(i) = json.find(&pat) else {
        return Vec::new();
    };
    let rest = &json[i + pat.len()..];
    let Some(end) = rest.find(']') else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut chars = rest[..end].chars();
    while let Some(c) = chars.next() {
        if c == '"' {
            let mut s = String::new();
            while let Some(ch) = chars.next() {
                match ch {
                    '\\' => {
                        if let Some(n) = chars.next() {
                            s.push(n);
                        }
                    }
                    '"' => break,
                    _ => s.push(ch),
                }
            }
            out.push(s);
        }
    }
    out
}

// ---------------- панель ----------------

#[derive(Clone)]
struct AppDef {
    id: String,
    title: String,
    subtitle: String,
    glyph: String,
    icon: String,
    color: (u8, u8, u8),
}

fn builtin_apps() -> Vec<AppDef> {
    let mut apps = vec![
        AppDef {
            id: "fastfetch".into(),
            title: "Fastfetch".into(),
            subtitle: "Системная информация в терминале".into(),
            glyph: "F".into(),
            icon: "M 12 3 L 14.5 9.5 L 21 12 L 14.5 14.5 L 12 21 L 9.5 14.5 L 3 12 L 9.5 9.5 Z".into(),
            color: (208, 77, 109),
        },
        AppDef {
            id: "term".into(),
            title: "XTerm".into(),
            subtitle: "Терминал".into(),
            glyph: ">_".into(),
            icon: "M 4 17 L 10 11 L 4 5 M 12 19 L 20 19".into(),
            color: (200, 110, 70),
        },
        AppDef {
            id: "settings".into(),
            title: "Настройки xyevi".into(),
            subtitle: "Оформление и поведение WM".into(),
            glyph: "S".into(),
            icon: "M 4 6 H 20 M 4 12 H 20 M 4 18 H 20 M 9 3 V 9 M 15 9 V 15 M 7 15 V 21".into(),
            color: (130, 90, 190),
        },
        AppDef {
            id: "info".into(),
            title: "О системе".into(),
            subtitle: "Сводка axyevsi".into(),
            glyph: "i".into(),
            icon: "M 12 3 C 7 3 3 7 3 12 C 3 17 7 21 12 21 C 17 21 21 17 21 12 C 21 7 17 3 12 3 Z M 12 11 V 16 M 12 8 V 8.2".into(),
            color: (80, 140, 200),
        },
        AppDef {
            id: "reload".into(),
            title: "Перечитать конфиг WM".into(),
            subtitle: "xyevi reload".into(),
            glyph: "R".into(),
            icon: "M 20 12 C 20 16.4 16.4 20 12 20 C 7.6 20 4 16.4 4 12 C 4 7.6 7.6 4 12 4 C 14.8 4 17.3 5.4 18.8 7.6 M 19 3 V 8 H 14".into(),
            color: (170, 110, 70),
        },
    ];
    // .desktop-приложения из системы.
    #[cfg(target_os = "linux")]
    {
        if let Ok(rd) = std::fs::read_dir("/usr/share/applications") {
            for e in rd.flatten() {
                let path = e.path();
                if path.extension().and_then(|s| s.to_str()) != Some("desktop") {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let mut name = String::new();
                let mut exec = String::new();
                let mut no_display = false;
                for line in text.lines() {
                    if let Some(v) = line.strip_prefix("Name=") {
                        if name.is_empty() {
                            name = v.trim().to_string();
                        }
                    } else if let Some(v) = line.strip_prefix("Exec=") {
                        if exec.is_empty() {
                            exec = v.trim().to_string();
                        }
                    } else if line.trim() == "NoDisplay=true" {
                        no_display = true;
                    }
                }
                if no_display || name.is_empty() || exec.is_empty() {
                    continue;
                }
                if name.eq_ignore_ascii_case("xterm") || name.eq_ignore_ascii_case("uxterm") {
                    continue;
                }
                let glyph = name
                    .chars()
                    .next()
                    .unwrap_or('•')
                    .to_uppercase()
                    .to_string();
                apps.push(AppDef {
                    id: format!("exec:{exec}"),
                    title: name,
                    subtitle: "Приложение".into(),
                    glyph,
                    icon: "M 4 5 H 20 V 19 H 4 Z M 4 9 H 20".into(),
                    color: (168, 61, 90),
                });
            }
        }
    }
    apps
}

fn filter_apps(all: &[AppDef], query: &str) -> Vec<AppItem> {
    let q = query.trim().to_lowercase();
    all.iter()
        .filter(|a| {
            q.is_empty()
                || a.title.to_lowercase().contains(&q)
                || a.subtitle.to_lowercase().contains(&q)
        })
        .enumerate()
        .map(|(i, a)| AppItem {
            id: a.id.clone().into(),
            title: a.title.clone().into(),
            subtitle: a.subtitle.clone().into(),
            glyph: a.glyph.clone().into(),
            icon: a.icon.clone().into(),
            accent: slint::Color::from_rgb_u8(a.color.0, a.color.1, a.color.2),
            selected: i == 0,
        })
        .collect()
}

fn set_launcher_apps(launcher: &Launcher, all: &[AppDef], query: &str) {
    let items = filter_apps(all, query);
    launcher.set_apps(slint::ModelRc::from(std::rc::Rc::new(
        slint::VecModel::from(items),
    )));
}

fn info_text() -> String {
    format!(
        "  Distro : axyevsi Linux 0.1 (wine)\n  Kernel : {}\n  CPU    : {}\n  GPU    : {}\n  Uptime : {}\n  Shell  : {}\n  Host   : {}@{}",
        sysinfo::kernel(),
        sysinfo::cpu_name(),
        sysinfo::gpu_name(),
        sysinfo::uptime(),
        sysinfo::shell(),
        sysinfo::user(),
        sysinfo::hostname(),
    )
}

fn load_logo() -> slint::Image {
    for p in [
        "/usr/share/axyevsi/logo.png",
        "/usr/share/axyevsi/icons/axyevsi-app-256.png",
    ] {
        if let Ok(img) = slint::Image::load_from_path(std::path::Path::new(p)) {
            return img;
        }
    }
    slint::Image::default()
}

fn load_logo_wide() -> slint::Image {
    for p in [
        "/usr/share/axyevsi/logo-wide.png",
        "/usr/share/axyevsi/icons/axyevsi-256.png",
    ] {
        if let Ok(img) = slint::Image::load_from_path(std::path::Path::new(p)) {
            return img;
        }
    }
    load_logo()
}

fn launch_app(id: &str) {
    let exe = std::env::current_exe().ok();
    match id {
        "term" => {
            let _ = std::process::Command::new("xterm")
                .args(["-bg", "#1B0710", "-fg", "#F2D9E0", "-fa", "DejaVu Sans Mono", "-fs", "10"])
                .spawn();
        }
        "fastfetch" => {
            let _ = std::process::Command::new("xterm")
                .args([
                    "-bg",
                    "#1B0710",
                    "-fg",
                    "#F2D9E0",
                    "-fa",
                    "DejaVu Sans Mono",
                    "-fs",
                    "10",
                    "-e",
                    "/usr/bin/bash",
                    "-c",
                    "L=/usr/share/axyevsi/ascii/logo-ansi.txt; if [ -f \"$L\" ]; then fastfetch --logo \"$L\" --color-keys \"#A83D5A\" --color-title \"#D04D6D\" --color-separator \"#7A1F3D\"; else fastfetch; fi; exec /usr/bin/bash",
                ])
                .spawn();
        }
        "info" => spawn_self("info"),
        "settings" => {
            if let Some(exe) = exe {
                let _ = std::process::Command::new(exe).arg("settings").spawn();
            }
        }
        "reload" => {
            let _ = ipc("reload");
        }
        other => {
            if let Some(cmd) = other.strip_prefix("exec:") {
                let cmd = cmd.split('%').next().unwrap_or(cmd).trim();
                let _ = std::process::Command::new("sh").args(["-c", cmd]).spawn();
            }
        }
    }
}

fn spawn_self(arg: &str) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg(arg).spawn();
    }
}

fn run_panel() -> Result<()> {
    let ui = Panel::new()?;
    ui.set_logo(load_logo());

    // Воркспейсы.
    ui.on_workspace_clicked(|ws| {
        let _ = ipc(&format!("workspace {ws}"));
    });
    // Лаунчер и «О системе» — отдельные процессы-окна (как rofi / панель).
    ui.on_launcher_clicked(|| spawn_self("launcher"));
    ui.on_info_clicked(|| spawn_self("info"));
    ui.on_sidebar_clicked(|| spawn_self("sidebar"));
    ui.on_power_clicked(|| spawn_self("power"));
    // Настройки.
    ui.on_settings_clicked(|| spawn_self("settings"));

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

/// Демо-режим для скриншотов: панель + через пару секунд лаунчер и «О системе».
fn run_demo() -> Result<()> {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(1400));
        spawn_self("launcher");
    });
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(2000));
        spawn_self("info");
    });
    run_panel()
}

/// Демо-режим 2: панель + выезжающий правый «Центр управления».
fn run_demo2() -> Result<()> {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(1400));
        spawn_self("sidebar");
    });
    run_panel()
}

/// Приветственная карточка горячих клавиш (как в Niri): закрывается любой клавишей или кликом.
fn run_hotkeys() -> Result<()> {
    let ui = Hotkeys::new()?;
    ui.on_dismiss(|| {
        let _ = slint::quit_event_loop();
    });
    let _ = ui.show();
    {
        let w = ui.as_weak();
        let t = slint::Timer::default();
        t.start(slint::TimerMode::SingleShot, Duration::from_millis(30), move || {
            if let Some(ui) = w.upgrade() {
                ui.set_anim(1.0);
            }
        });
        std::mem::forget(t);
    }
    ui.run()?;
    Ok(())
}

fn run_power() -> Result<()> {
    let ui = Power::new()?;
    ui.on_dismiss(|| {
        let _ = slint::quit_event_loop();
    });
    ui.on_action(|a| {
        let s = a.to_string();
        match s.as_str() {
            "reboot" => {
                let _ = std::process::Command::new("systemctl").arg("reboot").spawn();
            }
            "shutdown" => {
                let _ = std::process::Command::new("systemctl").arg("poweroff").spawn();
            }
            _ => {}
        }
        let _ = slint::quit_event_loop();
    });
    let _ = ui.show();
    {
        let w = ui.as_weak();
        let t = slint::Timer::default();
        t.start(slint::TimerMode::SingleShot, Duration::from_millis(30), move || {
            if let Some(ui) = w.upgrade() {
                ui.set_anim(1.0);
            }
        });
        std::mem::forget(t);
    }
    ui.run()?;
    Ok(())
}

fn run_sidebar() -> Result<()> {
    let ui = Sidebar::new()?;
    ui.set_logo(load_logo());
    refresh_sidebar(&ui);

    ui.on_dismiss(|| {
        let _ = slint::quit_event_loop();
    });
    ui.on_action(|a| {
        let s = a.to_string();
        match s.as_str() {
            "launcher" => spawn_self("launcher"),
            "info" => spawn_self("info"),
            "settings" => spawn_self("settings"),
            "term" => launch_app("term"),
            "reload" => {
                let _ = ipc("reload");
            }
            _ => {}
        }
    });

    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(1000),
        move || {
            if let Some(ui) = weak.upgrade() {
                refresh_sidebar(&ui);
            }
        },
    );

    let _ = ui.show();
    {
        let w = ui.as_weak();
        let t = slint::Timer::default();
        t.start(slint::TimerMode::SingleShot, Duration::from_millis(40), move || {
            if let Some(ui) = w.upgrade() {
                ui.set_anim(1.0);
            }
        });
        std::mem::forget(t);
    }
    ui.run()?;
    Ok(())
}

fn refresh_sidebar(ui: &Sidebar) {
    use slint::SharedString;
    ui.set_clock(SharedString::from(sysinfo::clock()));
    ui.set_date_text(SharedString::from(sysinfo::date_short()));
    ui.set_calendar_text(SharedString::from(sysinfo::calendar()));
    ui.set_host_text(SharedString::from(format!(
        "{}@{}",
        sysinfo::user(),
        sysinfo::hostname()
    )));
    ui.set_uptime_text(SharedString::from(sysinfo::uptime()));
    ui.set_kernel_text(SharedString::from(sysinfo::kernel()));
    ui.set_cpu_text(SharedString::from(format!("CPU {}%", sysinfo::cpu_percent())));
    let (iface, online) = sysinfo::network();
    ui.set_net(SharedString::from(if online { iface } else { "offline".into() }));
    let (vol, muted) = sysinfo::volume();
    ui.set_volume(SharedString::from(if muted || vol == 0 {
        "—".to_string()
    } else {
        format!("{vol}%")
    }));
    if let Some(b) = sysinfo::battery() {
        ui.set_battery(SharedString::from(format!("{b}%")));
    } else {
        ui.set_battery(SharedString::from("AC"));
    }
    let (mu, mt) = sysinfo::mem();
    ui.set_mem_text(SharedString::from(format!("{mu} / {mt} МБ")));
    ui.set_mem_frac(if mt > 0 { mu as f32 / mt as f32 } else { 0.0 });
    ui.set_mem_pct_text(SharedString::from(format!(
        "{}%",
        if mt > 0 { (mu as f32 * 100.0 / mt as f32).round() as u32 } else { 0 }
    )));
    let (du, dt) = sysinfo::disk();
    ui.set_disk_text(SharedString::from(format!("{du} / {dt} МБ")));
    ui.set_disk_frac(if dt > 0 { du as f32 / dt as f32 } else { 0.0 });
    ui.set_disk_pct_text(SharedString::from(format!(
        "{}%",
        if dt > 0 { (du as f32 * 100.0 / dt as f32).round() as u32 } else { 0 }
    )));
}

fn run_launcher() -> Result<()> {
    use std::cell::Cell;
    use std::rc::Rc;

    let ui = Launcher::new()?;
    ui.set_logo(load_logo());
    ui.set_logo_wide(load_logo_wide());
    let all = Rc::new(builtin_apps());
    let initial = filter_apps(&all, "");
    ui.set_query("".into());
    ui.set_apps(slint::ModelRc::from(Rc::new(slint::VecModel::from(initial))));

    {
        let all = all.clone();
        let weak = ui.as_weak();
        ui.on_query_changed(move |q| {
            if let Some(ui) = weak.upgrade() {
                let items = filter_apps(&all, &q);
                ui.set_apps(slint::ModelRc::from(Rc::new(slint::VecModel::from(items))));
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_launch(move |id| {
            let id = id.to_string();
            if id == "info" {
                spawn_self("info");
            } else {
                launch_app(&id);
            }
            if let Some(ui) = weak.upgrade() {
                let _ = ui.hide();
            }
            let _ = slint::quit_event_loop();
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_dismiss(move || {
            if let Some(ui) = weak.upgrade() {
                let _ = ui.hide();
            }
            let _ = slint::quit_event_loop();
        });
    }

    let _ = ui.show();
    {
        let w = ui.as_weak();
        let t = slint::Timer::default();
        t.start(slint::TimerMode::SingleShot, Duration::from_millis(30), move || {
            if let Some(ui) = w.upgrade() {
                ui.set_anim(1.0);
            }
        });
        std::mem::forget(t);
    }
    ui.run()?;
    Ok(())
}

fn run_wallpaper() -> Result<()> {
    let ui = Wallpaper::new()?;
    ui.set_logo(load_logo());
    const PHASES: [(f32, f32, f32, f32, f32, f32); 4] = [
        (0.08, 0.04, 0.62, 0.50, 0.30, 0.62),
        (0.55, 0.10, 0.10, 0.55, 0.62, 0.28),
        (0.30, 0.30, 0.70, 0.12, 0.05, 0.50),
        (0.15, 0.52, 0.40, 0.62, 0.66, 0.06),
    ];
    let weak = ui.as_weak();
    let idx = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(5000),
        move || {
            if let Some(ui) = weak.upgrade() {
                let i = (idx.get() + 1) % PHASES.len();
                idx.set(i);
                let p = PHASES[i];
                ui.set_b1x(p.0);
                ui.set_b1y(p.1);
                ui.set_b2x(p.2);
                ui.set_b2y(p.3);
                ui.set_b3x(p.4);
                ui.set_b3y(p.5);
            }
        },
    );
    ui.run()?;
    Ok(())
}

enum DockAction {
    Focus(i32),
    Launch(&'static str),
}

/// К какому закреплённому приложению относится окно (0 — терминал, 1 — настройки,
/// 2 — «О системе», 3 — остальные).
fn dock_kind(title: &str) -> u8 {
    let t = title.to_lowercase();
    if t.contains("xterm")
        || t.contains("fastfetch")
        || t.contains("терминал")
        || t.contains("bash")
        || t.contains("root@")
    {
        0
    } else if t.contains("настрой") || t.contains("settings") {
        1
    } else if t.contains("систем") || t.contains("info") {
        2
    } else {
        3
    }
}

fn dock_item(index: i32, title: &str, focused: bool, running: bool) -> DockItem {
    let (icon, c1, c2) = app_visual(title);
    DockItem {
        index,
        title: title.into(),
        glyph: "".into(),
        icon: icon.into(),
        accent: slint::Color::from_rgb_u8(c1.0, c1.1, c1.2),
        accent2: slint::Color::from_rgb_u8(c2.0, c2.1, c2.2),
        focused,
        running,
    }
}

fn run_dock() -> Result<()> {
    let ui = Dock::new()?;
    let actions: std::rc::Rc<std::cell::RefCell<Vec<DockAction>>> =
        std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    refresh_dock(&ui, &actions);
    {
        let actions = actions.clone();
        ui.on_item_clicked(move |idx| {
            let act = actions.borrow().get(idx as usize).map(|a| match a {
                DockAction::Focus(i) => DockAction::Focus(*i),
                DockAction::Launch(k) => DockAction::Launch(k),
            });
            match act {
                Some(DockAction::Focus(i)) => {
                    let _ = ipc(&format!("focus {i}"));
                }
                Some(DockAction::Launch(k)) => launch_app(k),
                None => {}
            }
        });
    }
    ui.on_all_apps_clicked(|| spawn_self("launcher"));

    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(700),
        move || {
            if let Some(ui) = weak.upgrade() {
                refresh_dock(&ui, &actions);
            }
        },
    );

    let _ = ui.show();
    {
        let w = ui.as_weak();
        let t = slint::Timer::default();
        t.start(slint::TimerMode::SingleShot, Duration::from_millis(40), move || {
            if let Some(ui) = w.upgrade() {
                ui.set_anim(1.0);
            }
        });
        std::mem::forget(t);
    }
    ui.run()?;
    Ok(())
}

fn app_visual(title: &str) -> (&'static str, (u8, u8, u8), (u8, u8, u8)) {
    let t = title.to_lowercase();
    if t.contains("xterm")
        || t.contains("fastfetch")
        || t.contains("терминал")
        || t.contains("bash")
        || t.contains("root@")
    {
        ("M 4 17 L 10 11 L 4 5 M 12 19 L 20 19", (224, 138, 76), (168, 61, 90))
    } else if t.contains("настрой") || t.contains("settings") {
        ("M 4 6 H 20 M 4 12 H 20 M 4 18 H 20 M 9 3 V 9 M 15 9 V 15 M 7 15 V 21", (155, 107, 214), (91, 45, 142))
    } else if t.contains("лаунчер") || t.contains("launcher") || t.contains("приложен") {
        ("M 11 4 C 6.58 4 3 7.58 3 12 C 3 16.42 6.58 20 11 20 C 15.42 20 19 16.42 19 12 C 19 7.58 15.42 4 11 4 Z M 16.5 16.5 L 21 21", (224, 86, 118), (122, 31, 61))
    } else if t.contains("систем") || t.contains("info") {
        ("M 12 3 C 7 3 3 7 3 12 C 3 17 7 21 12 21 C 17 21 21 17 21 12 C 21 7 17 3 12 3 Z M 12 11 V 16 M 12 8 V 8.2", (111, 168, 220), (47, 94, 142))
    } else if t.contains("xyevi") || t.contains("shell") {
        ("M 12 3 L 14.5 9.5 L 21 12 L 14.5 14.5 L 12 21 L 9.5 14.5 L 3 12 L 9.5 9.5 Z", (217, 138, 155), (168, 61, 90))
    } else {
        ("M 4 5 H 20 V 19 H 4 Z M 4 9 H 20", (190, 120, 150), (100, 40, 70))
    }
}

fn refresh_dock(ui: &Dock, actions: &std::rc::Rc<std::cell::RefCell<Vec<DockAction>>>) {
    let mut tasks: Vec<String> = Vec::new();
    let mut focused: Option<String> = None;
    if let Some(json) = ipc("status") {
        tasks = json_string_array(&json, "tasks");
        focused = json_field(&json, "focused").filter(|t| t != "null");
    }
    let mut items: Vec<DockItem> = Vec::new();
    let mut acts: Vec<DockAction> = Vec::new();

    // Закреплённые приложения: всегда видны, даже если ничего не запущено.
    // Если приложение уже открыто — клик фокусирует его окно, иначе запускает.
    let pinned: [(u8, &'static str, &'static str); 3] = [
        (0, "xterm", "term"),
        (1, "Настройки axyevsi", "settings"),
        (2, "О системе", "info"),
    ];
    let mut claimed: Vec<usize> = Vec::new();
    for (kind, visual_title, key) in pinned {
        let found = tasks
            .iter()
            .enumerate()
            .find(|(i, t)| dock_kind(t) == kind && !claimed.contains(i))
            .map(|(i, t)| (i, t.clone()));
        let idx = acts.len() as i32;
        if let Some((i, t)) = found {
            claimed.push(i);
            acts.push(DockAction::Focus(i as i32));
            items.push(dock_item(
                idx,
                visual_title,
                focused.as_deref() == Some(t.as_str()),
                true,
            ));
        } else {
            acts.push(DockAction::Launch(key));
            items.push(dock_item(idx, visual_title, false, false));
        }
    }
    // Остальные запущенные окна (и лишние копии закреплённых).
    for (i, t) in tasks.iter().enumerate() {
        if claimed.contains(&i) {
            continue;
        }
        let idx = acts.len() as i32;
        acts.push(DockAction::Focus(i as i32));
        items.push(dock_item(idx, t, focused.as_deref() == Some(t.as_str()), true));
    }
    *actions.borrow_mut() = acts;

    // Ширина подстраивается под число элементов: 12 + N×46 + (N)×10 + 12 + разделитель + кнопка.
    let n = items.len() as f32;
    let w = 101.0 + 56.0 * n;
    ui.window()
        .set_size(slint::LogicalSize::new(w, 66.0));
    ui.set_items(slint::ModelRc::from(std::rc::Rc::new(
        slint::VecModel::from(items),
    )));
}

fn run_info() -> Result<()> {
    let ui = Info::new()?;
    ui.set_logo(load_logo());
    ui.set_logo_wide(load_logo_wide());
    ui.set_info_text(info_text().into());

    {
        let weak = ui.as_weak();
        ui.on_dismiss(move || {
            if let Some(ui) = weak.upgrade() {
                let _ = ui.hide();
            }
            let _ = slint::quit_event_loop();
        });
    }

    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(1000),
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_info_text(info_text().into());
            }
        },
    );

    let _ = ui.show();
    {
        let w = ui.as_weak();
        let t = slint::Timer::default();
        t.start(slint::TimerMode::SingleShot, Duration::from_millis(30), move || {
            if let Some(ui) = w.upgrade() {
                ui.set_anim(1.0);
            }
        });
        std::mem::forget(t);
    }
    ui.run()?;
    Ok(())
}

fn refresh_panel(ui: &Panel) {
    use slint::SharedString;
    ui.set_clock(SharedString::from(sysinfo::clock()));
    ui.set_date_text(SharedString::from(sysinfo::date_short()));
    ui.set_cpu_text(SharedString::from(format!(
        "CPU {}%",
        sysinfo::cpu_percent()
    )));
    ui.set_mem_text(SharedString::from(format!("RAM {}", sysinfo::mem_short())));

    // Батарея.
    if let Some(b) = sysinfo::battery() {
        ui.set_battery(SharedString::from(format!("{b}%")));
    } else {
        ui.set_battery(SharedString::from("AC"));
    }

    // Сеть.
    let (iface, online) = sysinfo::network();
    ui.set_net(SharedString::from(if online {
        iface
    } else {
        "offline".to_string()
    }));

    // Громкость.
    let (vol, muted) = sysinfo::volume();
    ui.set_volume(SharedString::from(if muted || vol == 0 {
        "—".to_string()
    } else {
        format!("{vol}%")
    }));

    // Раскладка.
    ui.set_lang(SharedString::from(sysinfo::layout()));

    // Статус WM по IPC (режим/воркспейс/заголовок).
    if let Some(json) = ipc("status") {
        if let Some(mode) = json_field(&json, "mode") {
            ui.set_mode(SharedString::from(mode));
        }
        if let Some(ws) = json_field(&json, "workspace").and_then(|v| v.parse::<i32>().ok()) {
            ui.set_workspace(ws);
        }
        if let Some(wsc) = json_field(&json, "workspaces").and_then(|v| v.parse::<i32>().ok()) {
            let list: Vec<i32> = (1..=wsc).collect();
            ui.set_ws_list(slint::ModelRc::from(std::rc::Rc::new(
                slint::VecModel::from(list),
            )));
        }
        if let Some(t) = json_field(&json, "focused") {
            ui.set_title_text(SharedString::from(if t != "null" { t } else { String::new() }));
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
