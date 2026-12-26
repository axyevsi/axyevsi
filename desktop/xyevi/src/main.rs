//! xyevi — оконный менеджер axyevsi (X11, Rust).
//!
//! Каркас с тремя режимами раскладки:
//!   * Tiling   — обычный тайлинг («оконник»);
//!   * Canvas   — бесконечный 2D-холст (окна свободно, панорама/зум);
//!   * Scroll   — Niri-style горизонтальная прокрутка колонок.
//!
//! Конфиг читается из `~/.config/xyevi/config.kdl`.
//! Это рабочий скелет: подключение к X, управление окнами, обработка событий,
//! переключение режимов. Полные раскладки развиваются в Фазе 4.

mod config;
mod layout;

use anyhow::{Context, Result};
use config::XyeviConfig;
use layout::{Geometry, Mode};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

struct Wm {
    conn: RustConnection,
    screen_num: usize,
    #[allow(dead_code)]
    root: Window,
    mode: Mode,
    config: XyeviConfig,
    windows: Vec<Window>,
}

impl Wm {
    fn new() -> Result<Self> {
        let (conn, screen_num) = RustConnection::connect(None)
            .context("не удалось подключиться к X-серверу (DISPLAY задан?)")?;
        let screen = &conn.setup().roots[screen_num];
        let root = screen.root;

        // Слушаем события корневого окна, необходимые WM.
        let event_mask = EventMask::SUBSTRUCTURE_REDIRECT
            | EventMask::SUBSTRUCTURE_NOTIFY
            | EventMask::BUTTON_PRESS
            | EventMask::POINTER_MOTION;
        conn.change_window_attributes(
            root,
            &ChangeWindowAttributesAux::new().event_mask(event_mask),
        )?;

        // Собственный курсор по умолчанию (не обязателен для работы).
        conn.flush()?;

        let config = XyeviConfig::load().unwrap_or_default();
        let mode = config.mode;

        Ok(Wm {
            conn,
            screen_num,
            root,
            mode,
            config,
            windows: Vec::new(),
        })
    }

    fn run(&mut self) -> Result<()> {
        println!(
            "xyevi: запущен, режим = {} (gaps={}, border={})",
            self.mode.as_str(),
            self.config.gaps,
            self.config.border
        );
        loop {
            let event = self.conn.wait_for_event()?;
            match event {
                Event::MapRequest(e) => self.on_map_request(e.window)?,
                Event::ConfigureRequest(e) => self.on_configure_request(&e)?,
                Event::UnmapNotify(e) => {
                    self.windows.retain(|w| *w != e.window);
                    self.arrange()?;
                }
                Event::DestroyNotify(e) => {
                    self.windows.retain(|w| *w != e.window);
                    self.arrange()?;
                }
                Event::KeyPress(e) => self.on_key(e)?,
                _ => {}
            }
        }
    }

    fn on_map_request(&mut self, win: Window) -> Result<()> {
        self.conn
            .change_window_attributes(win, &ChangeWindowAttributesAux::new().event_mask(
                EventMask::ENTER_WINDOW | EventMask::PROPERTY_CHANGE,
            ))?;
        self.conn.map_window(win)?;
        if !self.windows.contains(&win) {
            self.windows.push(win);
        }
        self.arrange()?;
        self.conn.flush()?;
        Ok(())
    }

    fn on_configure_request(&mut self, e: &ConfigureRequestEvent) -> Result<()> {
        let aux = ConfigureWindowAux::new()
            .x(e.x as i32)
            .y(e.y as i32)
            .width(e.width as u32)
            .height(e.height as u32)
            .border_width(e.border_width as u32)
            .sibling(e.sibling)
            .stack_mode(e.stack_mode);
        self.conn.configure_window(e.window, &aux)?;
        self.conn.flush()?;
        Ok(())
    }

    fn on_key(&mut self, e: KeyPressEvent) -> Result<()> {
        // Пример обработки: по коду клавиши переключаем режим.
        // Полноценные кейбинды (Niri-like) — из KDL в Фазе 4.
        match e.detail {
            26 => self.set_mode(Mode::Tiling), // 'r'
            38 => self.set_mode(Mode::Canvas), // 'a'
            39 => self.set_mode(Mode::Scroll), // 's'
            24 => std::process::exit(0),       // 'q'
            _ => {}
        }
        Ok(())
    }

    fn set_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            println!("xyevi: режим -> {}", mode.as_str());
            let _ = self.arrange();
        }
    }

    /// Переложить окна согласно текущему режиму.
    fn arrange(&mut self) -> Result<()> {
        let screen = &self.conn.setup().roots[self.screen_num];
        let geom = Geometry {
            x: 0,
            y: 0,
            width: screen.width_in_pixels,
            height: screen.height_in_pixels,
        };
        let rects = layout::arrange(self.mode, &geom, self.windows.len(), self.config.gaps);
        for (win, r) in self.windows.iter().zip(rects.iter()) {
            let aux = ConfigureWindowAux::new()
                .x(r.x as i32)
                .y(r.y as i32)
                .width(r.w as u32)
                .height(r.h as u32);
            self.conn.configure_window(*win, &aux)?;
        }
        self.conn.flush()?;
        Ok(())
    }
}

fn main() -> Result<()> {
    let mut wm = Wm::new()?;
    wm.run()
}
