//! Сбор системной информации для панели.
//!
//! На Linux читает /sys, /proc; на прочих ОС возвращает заглушки (панель
//! собирается и запускается для разработки где угодно).

/// Уровень заряда батареи в процентах, если есть.
pub fn battery() -> Option<u8> {
    #[cfg(target_os = "linux")]
    {
        let base = std::path::Path::new("/sys/class/power_supply");
        if let Ok(rd) = std::fs::read_dir(base) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with("BAT") {
                    let cap = e.path().join("capacity");
                    if let Ok(t) = std::fs::read_to_string(&cap) {
                        if let Ok(v) = t.trim().parse::<u8>() {
                            return Some(v);
                        }
                    }
                }
            }
        }
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Активный сетевой интерфейс и признак «онлайн».
pub fn network() -> (String, bool) {
    #[cfg(target_os = "linux")]
    {
        let base = std::path::Path::new("/sys/class/net");
        let mut wireless = String::new();
        let mut wired = String::new();
        if let Ok(rd) = std::fs::read_dir(base) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name == "lo" {
                    continue;
                }
                let carrier = e.path().join("carrier");
                let up = std::fs::read_to_string(&carrier)
                    .map(|s| s.trim() == "1")
                    .unwrap_or(false);
                if !up {
                    continue;
                }
                if name.starts_with("wl") {
                    wireless = name;
                } else if name.starts_with("en") || name.starts_with("eth") {
                    wired = name;
                }
            }
        }
        if !wireless.is_empty() {
            return (wireless, true);
        }
        if !wired.is_empty() {
            return (wired, true);
        }
        ("offline".into(), false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        ("offline".into(), false)
    }
}

/// Текущий расклад клавиатуры (например, "ru"/"us").
pub fn layout() -> String {
    #[cfg(target_os = "linux")]
    {
        // Читаем из XKB-групп, если возможно; иначе из env.
        if let Ok(v) = std::env::var("XYEVI_LAYOUT") {
            return v;
        }
        // /tmp/.X11-unix без setxkbmap недоступен — фолбэк.
        "us".into()
    }
    #[cfg(not(target_os = "linux"))]
    {
        "us".into()
    }
}

/// Громкость (0–100) и флаг mute: пробуем pactl/wpctl.
pub fn volume() -> (u8, bool) {
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        if let Ok(out) = Command::new("wpctl")
            .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout);
                let muted = s.contains("MUTED");
                let vol = s
                    .split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse::<f32>().ok())
                    .map(|f| (f * 100.0).round() as u8)
                    .unwrap_or(0);
                return (vol, muted);
            }
        }
        (0, false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        (65, false)
    }
}

/// Форматирование времени ЧЧ:ММ.
pub fn clock() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // Часовой пояс: XYEVI_TZ_OFFSET в часах (по умолчанию MSK = +3).
    let offset_h: i64 = std::env::var("XYEVI_TZ_OFFSET")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(3);
    let day = (secs + offset_h * 3600).rem_euclid(86400);
    format!("{:02}:{:02}", day / 3600, (day % 3600) / 60)
}
