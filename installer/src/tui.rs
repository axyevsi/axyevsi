//! TUI-установщик axyevsi (ratatui + crossterm).
//!
//! Мастер: Приветствие → Диск → ФС → DE → Доп.пакеты → Пользователь →
//! Подтверждение → Установка → Готово.

use crate::desktops::{self, DesktopEntry};
use crate::system::{self, DryRun, Installer, RealSystem, SystemConfig};
use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Terminal;
use std::io::stdout;

#[derive(PartialEq, Clone, Copy)]
enum Step {
    Welcome,
    Disk,
    Filesystem,
    Desktop,
    Extras,
    System,
    User,
    Confirm,
    Installing,
    Done,
}

pub struct App {
    step: Step,
    disks: Vec<String>,
    disk_idx: usize,
    root_fs: String,
    desktops: Vec<DesktopEntry>,
    de_idx: usize,
    extras: Vec<desktops::ExtraGroup>,
    extra_sel: Vec<bool>,
    extra_idx: usize,
    sys_cfg: SystemConfig,
    sys_field: usize, // 0=host 1=tz 2=locale 3=keymap
    username: String,
    password: String,
    user_field: usize, // 0=user,1=pass
    log: Vec<String>,
    root: std::path::PathBuf,
    real: bool,
}

impl App {
    pub fn new(real: bool) -> Self {
        let extras = desktops::extra_groups();
        let extra_sel = vec![true, true, false, true, false];
        App {
            step: Step::Welcome,
            disks: system::detect_disks(),
            disk_idx: 0,
            root_fs: "ext4".to_string(),
            desktops: desktops::desktops(),
            de_idx: 0,
            extras,
            extra_sel,
            extra_idx: 0,
            sys_cfg: SystemConfig::default(),
            sys_field: 0,
            username: String::from("user"),
            password: String::new(),
            user_field: 0,
            log: Vec::new(),
            root: system::default_root(),
            real,
        }
    }

    fn selected_packages(&self) -> Vec<String> {
        let mut pkgs = desktops::base_packages();
        for p in &self.desktops[self.de_idx].packages {
            pkgs.push(p.clone());
        }
        for (i, g) in self.extras.iter().enumerate() {
            if self.extra_sel.get(i).copied().unwrap_or(false) {
                pkgs.extend(g.packages.iter().cloned());
            }
        }
        pkgs
    }

    fn sys_field_str_mut(&mut self) -> &mut String {
        match self.sys_field {
            0 => &mut self.sys_cfg.hostname,
            1 => &mut self.sys_cfg.timezone,
            2 => &mut self.sys_cfg.locale,
            _ => &mut self.sys_cfg.keymap,
        }
    }

    fn next(&mut self) {
        self.step = match self.step {
            Step::Welcome => Step::Disk,
            Step::Disk => Step::Filesystem,
            Step::Filesystem => Step::Desktop,
            Step::Desktop => Step::Extras,
            Step::Extras => Step::System,
            Step::System => Step::User,
            Step::User => Step::Confirm,
            Step::Confirm => {
                self.log.clear();
                Step::Installing
            }
            other => other,
        };
    }

    fn prev(&mut self) {
        self.step = match self.step {
            Step::Disk => Step::Welcome,
            Step::Filesystem => Step::Disk,
            Step::Desktop => Step::Filesystem,
            Step::Extras => Step::Desktop,
            Step::System => Step::Extras,
            Step::User => Step::System,
            Step::Confirm => Step::User,
            other => other,
        };
    }

    fn handle_key(&mut self, code: KeyCode) -> Result<bool> {
        // Возвращает true = выйти из приложения.
        match self.step {
            Step::Welcome => match code {
                KeyCode::Enter | KeyCode::Char(' ') => self.next(),
                KeyCode::Esc | KeyCode::Char('q') => return Ok(true),
                _ => {}
            },
            Step::Disk => match code {
                KeyCode::Up | KeyCode::Char('k') => self.disk_idx = self.disk_idx.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.disk_idx + 1 < self.disks.len() {
                        self.disk_idx += 1;
                    }
                }
                KeyCode::Enter => self.next(),
                KeyCode::Esc => self.prev(),
                _ => {}
            }
            Step::Filesystem => match code {
                KeyCode::Char('1') => self.root_fs = "ext4".into(),
                KeyCode::Char('2') => self.root_fs = "xfs".into(),
                KeyCode::Up | KeyCode::Down => {
                    self.root_fs = if self.root_fs == "ext4" { "xfs".into() } else { "ext4".into() };
                }
                KeyCode::Enter => self.next(),
                KeyCode::Esc => self.prev(),
                _ => {}
            },
            Step::Desktop => match code {
                KeyCode::Up | KeyCode::Char('k') => self.de_idx = self.de_idx.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.de_idx + 1 < self.desktops.len() {
                        self.de_idx += 1;
                    }
                }
                KeyCode::Enter => self.next(),
                KeyCode::Esc => self.prev(),
                _ => {}
            },
            Step::Extras => match code {
                KeyCode::Up | KeyCode::Char('k') => self.extra_idx = self.extra_idx.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.extra_idx + 1 < self.extras.len() {
                        self.extra_idx += 1;
                    }
                }
                KeyCode::Char(' ') => {
                    if let Some(v) = self.extra_sel.get_mut(self.extra_idx) {
                        *v = !*v;
                    }
                }
                KeyCode::Enter => self.next(),
                KeyCode::Esc => self.prev(),
                _ => {}
            },
            Step::System => match code {
                KeyCode::Tab | KeyCode::Down => self.sys_field = (self.sys_field + 1) % 4,
                KeyCode::Up => self.sys_field = (self.sys_field + 3) % 4,
                KeyCode::Enter => self.next(),
                KeyCode::Esc => self.prev(),
                KeyCode::Backspace => {
                    self.sys_field_str_mut().pop();
                }
                KeyCode::Char(c) => {
                    self.sys_field_str_mut().push(c);
                }
                _ => {}
            },
            Step::User => match code {
                KeyCode::Tab | KeyCode::Down => self.user_field = 1 - self.user_field,
                KeyCode::Up => self.user_field = 1 - self.user_field,
                KeyCode::Enter => self.next(),
                KeyCode::Esc => self.prev(),
                KeyCode::Backspace => {
                    if self.user_field == 0 {
                        self.username.pop();
                    } else {
                        self.password.pop();
                    }
                }
                KeyCode::Char(c) => {
                    if self.user_field == 0 {
                        self.username.push(c);
                    } else {
                        self.password.push(c);
                    }
                }
                _ => {}
            },
            Step::Confirm => match code {
                KeyCode::Enter => self.next(),
                KeyCode::Esc => self.prev(),
                KeyCode::Char('q') => return Ok(true),
                _ => {}
            },
            Step::Installing => {} // обрабатывается отдельно
            Step::Done => match code {
                KeyCode::Enter | KeyCode::Esc | KeyCode::Char('q') => return Ok(true),
                _ => {}
            },
        }
        Ok(false)
    }
}

pub fn run(real: bool) -> Result<()> {
    enable_raw_mode()?;
    let mut out = stdout();
    execute!(out, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(out);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(real);
    let res = event_loop(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    res
}

fn event_loop<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
) -> Result<()> {
    loop {
        terminal.draw(|f| draw(f, app))?;

        if app.step == Step::Installing {
            run_installation(app)?;
            app.step = Step::Done;
            continue;
        }

        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                if app.handle_key(key.code)? {
                    return Ok(());
                }
            }
        }
    }
}

fn run_installation(app: &mut App) -> Result<()> {
    let disk = app.disks[app.disk_idx].clone();
    let pkgs = app.selected_packages();

    app.log.push("Разметка диска и форматирование…".into());
    app.log.push(format!("  диск: {disk}  ФС: {}", app.root_fs));

    let mut sys: Box<dyn Installer> = if app.real {
        Box::new(RealSystem::new(
            std::env::var("AXY_REPOS").unwrap_or_else(|_| "https://repo.axyevsi.org/x86_64".into()),
            false,
        ))
    } else {
        Box::new(DryRun::new())
    };

    let root = app.root.clone();
    sys.partition_and_format(&disk, &app.root_fs)?;
    app.log.push("✓ раздел размечен".into());
    sys.mount_target(&disk, &root)?;
    app.log.push("✓ целевая ФС смонтирована".into());
    app.log.push(format!("Установка {} пакетов через axy…", pkgs.len()));
    sys.bootstrap_packages(&root, &pkgs)?;
    app.log.push("✓ пакеты установлены".into());
    sys.write_os_release(&root)?;
    app.log.push("✓ os-release записан".into());
    sys.configure_system(&root, &app.sys_cfg.clone())?;
    app.log.push(format!(
        "✓ система настроена (host={} tz={} locale={} keymap={})",
        app.sys_cfg.hostname, app.sys_cfg.timezone, app.sys_cfg.locale, app.sys_cfg.keymap
    ));
    sys.create_user(&root, &app.username, &app.password)?;
    app.log.push(format!("✓ пользователь {} создан", app.username));
    sys.install_bootloader(&disk, &root)?;
    app.log.push("✓ загрузчик установлен".into());
    sys.finalize(&root)?;
    app.log.push("✓ fstab сгенерирован".into());
    app.log.push("".into());
    app.log.push("Установка завершена. Перезагрузите систему.".into());
    Ok(())
}

// ---------------- rendering ----------------

fn draw(f: &mut ratatui::Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(f.area());

    // Заголовок
    let title = Paragraph::new(Line::from(vec![
        Span::styled(" axyevsi ", Style::default().fg(Color::Rgb(217, 138, 155)).add_modifier(Modifier::BOLD)),
        Span::styled("installer", Style::default().fg(Color::Rgb(168, 61, 90))),
    ]))
    .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(Color::Rgb(122, 31, 61))));
    f.render_widget(title, chunks[0]);

    let body = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Rgb(122, 31, 61)))
        .title(format!(" {} ", step_title(app.step)));
    let inner = body.inner(chunks[1]);
    f.render_widget(body, chunks[1]);

    match app.step {
        Step::Welcome => draw_welcome(f, inner),
        Step::Disk => draw_disk(f, app, inner),
        Step::Filesystem => draw_fs(f, app, inner),
        Step::Desktop => draw_desktop(f, app, inner),
        Step::Extras => draw_extras(f, app, inner),
        Step::System => draw_system(f, app, inner),
        Step::User => draw_user(f, app, inner),
        Step::Confirm => draw_confirm(f, app, inner),
        Step::Installing | Step::Done => draw_install(f, app, inner),
    }

    // Подвал — подсказки
    let keys = Paragraph::new(hint(app.step))
        .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(Color::Rgb(74, 58, 64))));
    f.render_widget(keys, chunks[2]);
}

fn step_title(s: Step) -> &'static str {
    match s {
        Step::Welcome => "Добро пожаловать",
        Step::Disk => "1/7 — Выбор диска",
        Step::Filesystem => "2/7 — Файловая система",
        Step::Desktop => "3/7 — Окружение / WM",
        Step::Extras => "4/7 — Дополнительные пакеты",
        Step::System => "5/7 — Параметры системы",
        Step::User => "6/7 — Пользователь",
        Step::Confirm => "7/7 — Подтверждение",
        Step::Installing => "Установка",
        Step::Done => "Готово",
    }
}

fn hint(s: Step) -> &'static str {
    match s {
        Step::Welcome => " Enter — начать   Esc/q — выход",
        Step::Disk => " ↑/↓ — выбор   Enter — далее   Esc — назад",
        Step::Filesystem => " 1/2 или ↑/↓ — ФС   Enter — далее   Esc — назад",
        Step::Desktop => " ↑/↓ — выбор DE/WM   Enter — далее   Esc — назад",
        Step::Extras => " ↑/↓ — навигация   Space — вкл/выкл   Enter — далее   Esc — назад",
        Step::System => " Tab — поле   ввод   Enter — далее   Esc — назад",
        Step::User => " Tab — поле   ввод   Enter — далее   Esc — назад",
        Step::Confirm => " Enter — установить   Esc — назад   q — выход",
        Step::Installing => " идёт установка…",
        Step::Done => " Enter/Esc/q — выход",
    }
}

fn draw_welcome(f: &mut ratatui::Frame, area: Rect) {
    let text = vec![
        Line::from(""),
        Line::from(Span::styled(
            "   axyevsi   ",
            Style::default().fg(Color::Rgb(217, 138, 155)).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("  Независимый Linux-дистрибутив на Rust."),
        Line::from("  Свой пакетный менеджер axy, свой WM xyevi."),
        Line::from(""),
        Line::from(Span::styled(
            "  Этот мастер установит систему на выбранный диск.",
            Style::default().fg(Color::Rgb(168, 61, 90)),
        )),
    ];
    f.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), area);
}

fn draw_disk(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let items: Vec<ListItem> = app
        .disks
        .iter()
        .map(|d| ListItem::new(format!("  {d}")))
        .collect();
    let list = List::new(items)
        .highlight_style(Style::default().bg(Color::Rgb(122, 31, 61)).fg(Color::Rgb(217, 138, 155)).add_modifier(Modifier::BOLD))
        .highlight_symbol("▶ ");
    let mut state = ListState::default();
    state.select(Some(app.disk_idx));
    f.render_stateful_widget(list, area, &mut state);
}

fn draw_fs(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let opts = [("ext4", "1"), ("xfs", "2")];
    let mut lines = vec![Line::from("  Выберите файловую систему для корня:"), Line::from("")];
    for (fs, key) in opts {
        let mark = if app.root_fs == fs { "● " } else { "○ " };
        let style = if app.root_fs == fs {
            Style::default().fg(Color::Rgb(217, 138, 155)).add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        lines.push(Line::from(Span::styled(format!("   {mark}[{key}] {fs}"), style)));
    }
    f.render_widget(Paragraph::new(lines), area);
}

fn draw_desktop(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let items: Vec<ListItem> = app
        .desktops
        .iter()
        .map(|d| {
            ListItem::new(vec![
                Line::from(format!("  {}  [{}]", d.name, d.kind)),
                Line::from(Span::styled(
                    format!("     {}", d.summary),
                    Style::default().fg(Color::Rgb(120, 120, 130)),
                )),
            ])
        })
        .collect();
    let list = List::new(items)
        .highlight_style(Style::default().bg(Color::Rgb(122, 31, 61)).fg(Color::Rgb(217, 138, 155)))
        .highlight_symbol("▶ ");
    let mut state = ListState::default();
    state.select(Some(app.de_idx));
    f.render_stateful_widget(list, area, &mut state);
}

fn draw_extras(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let items: Vec<ListItem> = app
        .extras
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let on = app.extra_sel.get(i).copied().unwrap_or(false);
            let mark = if on { "[x]" } else { "[ ]" };
            ListItem::new(format!("  {mark} {}", g.name))
        })
        .collect();
    let list = List::new(items)
        .highlight_style(Style::default().bg(Color::Rgb(122, 31, 61)).fg(Color::Rgb(217, 138, 155)))
        .highlight_symbol("▶ ");
    let mut state = ListState::default();
    state.select(Some(app.extra_idx));
    f.render_stateful_widget(list, area, &mut state);
}

fn draw_user(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let user_style = if app.user_field == 0 {
        Style::default().fg(Color::Rgb(217, 138, 155)).add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };
    let pass_style = if app.user_field == 1 {
        Style::default().fg(Color::Rgb(217, 138, 155)).add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };
    let masked: String = "*".repeat(app.password.len());
    let lines = vec![
        Line::from("  Создание пользователя:"),
        Line::from(""),
        Line::from(Span::styled(format!("  Имя:    {}_", app.username), user_style)),
        Line::from(Span::styled(format!("  Пароль: {masked}_"), pass_style)),
        Line::from(""),
        Line::from(Span::styled(
            "  Пользователь войдёт в группы wheel, video, audio.",
            Style::default().fg(Color::Rgb(120, 120, 130)),
        )),
    ];
    f.render_widget(Paragraph::new(lines), area);
}

fn draw_system(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let field = |active: bool, label: &str, val: &str| {
        let style = if active {
            Style::default().fg(Color::Rgb(217, 138, 155)).add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        Line::from(Span::styled(format!("  {label:<10} {val}_"), style))
    };
    let cfg = &app.sys_cfg;
    let lines = vec![
        Line::from("  Базовая конфигурация системы:"),
        Line::from(""),
        field(app.sys_field == 0, "Hostname:", &cfg.hostname),
        field(app.sys_field == 1, "Timezone:", &cfg.timezone),
        field(app.sys_field == 2, "Locale:", &cfg.locale),
        field(app.sys_field == 3, "Keymap:", &cfg.keymap),
        Line::from(""),
        Line::from(Span::styled(
            "  Примеры: Europe/Moscow, en_US.UTF-8, ru_RU.UTF-8, us, ru",
            Style::default().fg(Color::Rgb(120, 120, 130)),
        )),
    ];
    f.render_widget(Paragraph::new(lines), area);
}

fn draw_confirm(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let pkgs = app.selected_packages();
    let mut lines = vec![
        Line::from(Span::styled("  Проверьте параметры установки:", Style::default().add_modifier(Modifier::BOLD))),
        Line::from(""),
        Line::from(format!("  Диск:      {}", app.disks[app.disk_idx])),
        Line::from(format!("  ФС:        {}", app.root_fs)),
        Line::from(format!("  DE/WM:     {}", app.desktops[app.de_idx].name)),
        Line::from(format!("  Hostname:  {}", app.sys_cfg.hostname)),
        Line::from(format!("  Timezone:  {}", app.sys_cfg.timezone)),
        Line::from(format!("  Locale:    {}", app.sys_cfg.locale)),
        Line::from(format!("  Пользователь: {}", app.username)),
        Line::from(format!("  Пакетов:   {}", pkgs.len())),
        Line::from(""),
    ];
    if !app.real {
        lines.push(Line::from(Span::styled(
            "  ⚠ DRY-RUN: реальных изменений на диске НЕ будет.",
            Style::default().fg(Color::Rgb(217, 138, 155)),
        )));
    }
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

fn draw_install(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let lines: Vec<Line> = app
        .log
        .iter()
        .map(|l| Line::from(format!("  {l}")))
        .collect();
    let mut all = lines;
    if app.step == Step::Installing {
        all.push(Line::from(""));
        all.push(Line::from(Span::styled("  … установка идёт", Style::default().fg(Color::Rgb(168, 61, 90)))));
    }
    f.render_widget(Paragraph::new(all).wrap(Wrap { trim: false }), area);
}
