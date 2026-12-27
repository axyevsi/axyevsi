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

fn tz_offset_h() -> i64 {
    std::env::var("XYEVI_TZ_OFFSET")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(3)
}

/// Дата по-русски: «воскресенье, 27 декабря».
pub fn date() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = (secs + tz_offset_h() * 3600).div_euclid(86400);
    let (_, m, d) = civil_from_days(days);
    let wd = (days + 4).rem_euclid(7) as usize;
    const WEEKDAYS: [&str; 7] = [
        "воскресенье",
        "понедельник",
        "вторник",
        "среда",
        "четверг",
        "пятница",
        "суббота",
    ];
    const MONTHS: [&str; 12] = [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ];
    let w = WEEKDAYS.get(wd).copied().unwrap_or("");
    let mo = MONTHS
        .get((m as usize).saturating_sub(1))
        .copied()
        .unwrap_or("");
    format!("{w}, {d} {mo}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Имя хоста (для шапки панели).
pub fn hostname() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(s) = std::fs::read_to_string("/proc/sys/kernel/hostname") {
            let s = s.trim();
            if !s.is_empty() {
                return s.to_string();
            }
        }
    }
    "axyevsi".into()
}

/// Текущий пользователь.
pub fn user() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "root".into())
}

/// Версия ядра.
pub fn kernel() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(s) = std::fs::read_to_string("/proc/sys/kernel/osrelease") {
            return s.trim().to_string();
        }
    }
    String::new()
}

/// Uptime в компактном виде: «2 мин», «1 ч 05 мин», «3 д 4 ч».
pub fn uptime() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(s) = std::fs::read_to_string("/proc/uptime") {
            let secs = s
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0) as u64;
            return if secs < 60 {
                format!("{secs} сек")
            } else if secs < 3600 {
                format!("{} мин", secs / 60)
            } else if secs < 86400 {
                format!("{} ч {:02} мин", secs / 3600, (secs % 3600) / 60)
            } else {
                format!("{} д {} ч", secs / 86400, (secs % 86400) / 3600)
            };
        }
    }
    String::new()
}

/// (использовано МБ, всего МБ) по /proc/meminfo.
pub fn mem() -> (u32, u32) {
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
            let field = |name: &str| -> u64 {
                text.lines()
                    .find(|l| l.starts_with(name))
                    .and_then(|l| l.split_whitespace().nth(1))
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0)
            };
            let total_kb = field("MemTotal:");
            let avail_kb = field("MemAvailable:");
            let avail_kb = if avail_kb == 0 {
                field("MemFree:")
            } else {
                avail_kb
            };
            let total = (total_kb / 1024) as u32;
            let used = (total_kb.saturating_sub(avail_kb) / 1024) as u32;
            if total > 0 {
                return (used, total);
            }
        }
    }
    (0, 0)
}

/// Короткая дата для верхней панели: «27 дек, вс».
pub fn date_short() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = (secs + tz_offset_h() * 3600).div_euclid(86400);
    let (_, m, d) = civil_from_days(days);
    let wd = (days + 4).rem_euclid(7) as usize;
    const WD: [&str; 7] = ["вс", "пн", "вт", "ср", "чт", "пт", "сб"];
    const MO: [&str; 12] = [
        "янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек",
    ];
    let w = WD.get(wd).copied().unwrap_or("");
    let mo = MO
        .get((m as usize).saturating_sub(1))
        .copied()
        .unwrap_or("");
    format!("{w}, {d} {mo}")
}

/// Текстовый календарь текущего месяца (Пн..Вс) для сайдбара.
pub fn calendar() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = (secs + tz_offset_h() * 3600).div_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    const MONTHS: [&str; 12] = [
        "Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август",
        "Сентябрь", "Октябрь", "Ноябрь", "Декабрь",
    ];
    let first = days - (d as i64 - 1);
    let first_wd = (first + 3).rem_euclid(7); // Пн = 0
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    let next_first = days_from_civil(ny, nm, 1);
    let ndays = next_first - first;
    let mut out = format!("{} {}\n", MONTHS.get((m as usize).saturating_sub(1)).copied().unwrap_or(""), y);
    out.push_str("Пн Вт Ср Чт Пт Сб Вс\n");
    let mut line = String::new();
    for _ in 0..first_wd {
        line.push_str("   ");
    }
    for day in 1..=ndays {
        line.push_str(&format!("{day:>2} "));
        if (first_wd + day) % 7 == 0 {
            out.push_str(line.trim_end());
            out.push('\n');
            line.clear();
        }
    }
    if !line.trim().is_empty() {
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out.trim_end().to_string()
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

/// Загрузка CPU в процентах (дельта /proc/stat между вызовами).
pub fn cpu_percent() -> u32 {
    #[cfg(target_os = "linux")]
    {
        use std::sync::Mutex;
        static PREV: Mutex<Option<(u64, u64)>> = Mutex::new(None);
        if let Ok(text) = std::fs::read_to_string("/proc/stat") {
            if let Some(line) = text.lines().next() {
                let vals: Vec<u64> = line
                    .split_whitespace()
                    .skip(1)
                    .filter_map(|v| v.parse::<u64>().ok())
                    .collect();
                if vals.len() >= 4 {
                    let idle = vals[3] + vals.get(4).copied().unwrap_or(0);
                    let total: u64 = vals.iter().sum();
                    if let Ok(mut g) = PREV.lock() {
                        let res = if let Some((pt, pi)) = *g {
                            let dt = total.saturating_sub(pt);
                            let di = idle.saturating_sub(pi);
                            if dt > 0 {
                                (((dt - di) as f32) * 100.0 / dt as f32).round() as u32
                            } else {
                                0
                            }
                        } else {
                            0
                        };
                        *g = Some((total, idle));
                        return res.min(100);
                    }
                }
            }
        }
    }
    0
}

/// Короткая строка занятой памяти: «315M» или «1.9G».
pub fn mem_short() -> String {
    let (used, _) = mem();
    if used >= 1024 {
        format!("{:.1}G", used as f32 / 1024.0)
    } else {
        format!("{used}M")
    }
}

pub fn cpu_name() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/proc/cpuinfo") {
            for line in text.lines() {
                if let Some((k, v)) = line.split_once(':') {
                    if k.trim() == "model name" {
                        return v.trim().to_string();
                    }
                }
            }
        }
    }
    "CPU".into()
}

pub fn gpu_name() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/sys/class/drm/card0/device/uevent") {
            for line in text.lines() {
                if let Some(drv) = line.strip_prefix("DRIVER=") {
                    return match drv {
                        "bochs" | "bochs-drm" => "QEMU bochs DRM".into(),
                        "virtio-pci" | "virtio_gpu" => "virtio-gpu".into(),
                        other => format!("DRM: {other}"),
                    };
                }
            }
        }
    }
    "DRM / fbdev".into()
}

pub fn shell() -> String {
    std::env::var("SHELL").unwrap_or_else(|_| "/usr/bin/bash".into())
}

/// (использовано МБ, всего МБ) для корня `/` через `df -m /`.
pub fn disk() -> (u32, u32) {
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        if let Ok(out) = Command::new("df").args(["-m", "/"]).output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout);
                if let Some(line) = s.lines().nth(1) {
                    let f: Vec<&str> = line.split_whitespace().collect();
                    if f.len() >= 3 {
                        let total = f[1].parse::<u32>().unwrap_or(0);
                        let used = f[2].parse::<u32>().unwrap_or(0);
                        if total > 0 {
                            return (used, total);
                        }
                    }
                }
            }
        }
    }
    (0, 0)
}
