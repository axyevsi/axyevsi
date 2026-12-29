//! xyevi — оконный менеджер axyevsi (X11, чистый Rust через x11rb).
//!
//! Три режима раскладки:
//!   * Tiling   — обычный тайлинг («оконник», master + stack);
//!   * Canvas   — бесконечный 2D-холст (окна свободно по сетке);
//!   * Scroll   — Niri-style горизонтальная прокрутка колонок.
//!
//! Возможности: воркспейсы, клик-фокус, рамки с цветом активного окна,
//! KDL-кейбинды из `~/.config/xyevi/config.kdl`, IPC-статус для шелла.

mod config;
mod info;
mod layout;

use anyhow::{Context, Result};
use config::{Action, ModMask, XyeviConfig};
use info::{Shared, Status};
use layout::{Geometry, LayoutParams, Mode};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::shape::{self, ConnectionExt as ShapeExt, SK, SO};
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

// xproto-биты модификаторов.
const XMOD_SHIFT: u16 = 1;
const XMOD_LOCK: u16 = 2;
const XMOD_CTRL: u16 = 4;
const XMOD_MOD1: u16 = 8;
const XMOD_MOD2: u16 = 16; // NumLock обычно здесь
const XMOD_MOD4: u16 = 64; // Super обычно здесь
const RELEVANT: u16 = XMOD_SHIFT | XMOD_CTRL | XMOD_MOD1 | XMOD_MOD4;

struct Wm {
    conn: RustConnection,
    screen_num: usize,
    root: Window,
    mode: Mode,
    config: XyeviConfig,
    workspaces: Vec<Vec<Window>>,
    current_ws: usize,
    focused: Option<Window>,
    name_to_keycode: HashMap<String, u8>,
    status: Shared,
    wm_protocols: Atom,
    wm_delete: Atom,
    net_active_window: Atom,
    net_wm_name: Atom,
    cmd_atom: Atom,
    /// Окна-доки (наша верхняя панель xyevi-shell): не тайлятся, живут сверху.
    docks: Vec<Window>,
    /// Всплывающие окна шелла (лаунчер, «О системе»): плавают поверх, не тайлятся.
    floats: Vec<Window>,
    /// Высота зарезервированной верхней полосы под док.
    top_inset: i32,
    /// Фоновые окна (обои рабочего стола xyevi-wallpaper): всегда ниже всех.
    backgrounds: Vec<Window>,
    /// Нижний док (панель запущенных приложений) — плавает по центру снизу.
    bottom_dock: Option<Window>,
    /// Высота нижней зарезервированной полосы под док.
    bottom_inset: i32,
    /// Бесконечный 2D-холст (режим Canvas): мировые координаты окон, камера, зум.
    canvas_pos: HashMap<Window, (i32, i32)>,
    canvas_counter: usize,
    camera_x: i32,
    camera_y: i32,
    canvas_zoom: f32,
    canvas_init: bool,
    overview_prev: Option<(i32, i32, f32)>,
    /// Перетаскивание холста левой кнопкой мыши: последняя позиция указателя.
    canvas_drag: Option<(i16, i16)>,
}

impl Wm {
    fn new() -> Result<Self> {
        let (conn, screen_num) = RustConnection::connect(None)
            .context("не удалось подключиться к X-серверу (DISPLAY задан?)")?;
        let screen = &conn.setup().roots[screen_num];
        let root = screen.root;

        let event_mask = EventMask::SUBSTRUCTURE_REDIRECT
            | EventMask::SUBSTRUCTURE_NOTIFY
            | EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE
            | EventMask::POINTER_MOTION;
        conn.change_window_attributes(
            root,
            &ChangeWindowAttributesAux::new().event_mask(event_mask),
        )
        .context("не удалось стать оконным менеджером (уже запущен другой WM?)")?;

        let atom = |name: &str| -> Result<Atom> {
            Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
        };
        let wm_protocols = atom("WM_PROTOCOLS")?;
        let wm_delete = atom("WM_DELETE_WINDOW")?;
        let net_active_window = atom("_NET_ACTIVE_WINDOW")?;
        let net_wm_name = atom("_NET_WM_NAME")?;
        let cmd_atom = atom("XYEVI_CMD")?;

        // _NET_SUPPORTING_WM_CHECK
        let wm_check = atom("_NET_SUPPORTING_WM_CHECK")?;
        let _ = conn.change_property32(
            PropMode::REPLACE,
            root,
            wm_check,
            AtomEnum::WINDOW,
            &[root],
        );

        conn.flush()?;

        let config = XyeviConfig::load().unwrap_or_default();
        let mode = config.mode;
        let workspaces = vec![Vec::new(); config.workspaces.max(1) as usize];

        let status: Shared = Arc::new(Mutex::new(Status {
            mode: mode.as_str().to_string(),
            workspace: 1,
            workspaces: config.workspaces.max(1),
            windows: 0,
            focused: None,
            tasks: Vec::new(),
        }));

        let mut wm = Wm {
            conn,
            screen_num,
            root,
            mode,
            config,
            workspaces,
            current_ws: 0,
            focused: None,
            name_to_keycode: HashMap::new(),
            status,
            wm_protocols,
            wm_delete,
            net_active_window,
            net_wm_name,
            cmd_atom,
            docks: Vec::new(),
            floats: Vec::new(),
            top_inset: 0,
            backgrounds: Vec::new(),
            bottom_dock: None,
            bottom_inset: 0,
            canvas_pos: HashMap::new(),
            canvas_counter: 0,
            camera_x: 0,
            camera_y: 0,
            canvas_zoom: 1.0,
            canvas_init: false,
            overview_prev: None,
            canvas_drag: None,
        };
        wm.rebuild_keymap()?;
        wm.grab_keys()?;
        Ok(wm)
    }

    fn run(&mut self) -> Result<()> {
        println!(
            "xyevi: запущен, режим = {} (gaps {}/{}, border {})",
            self.mode.as_str(),
            self.config.gaps_inner,
            self.config.gaps_outer,
            self.config.border
        );
        info::spawn_ipc(self.status.clone(), self.cmd_atom, self.root);

        loop {
            let event = self.conn.wait_for_event()?;
            match event {
                Event::MapRequest(e) => self.on_map_request(e.window)?,
                Event::ConfigureRequest(e) => self.on_configure_request(&e)?,
                Event::UnmapNotify(e) => self.on_unmap(e.window)?,
                Event::DestroyNotify(e) => self.on_unmap(e.window)?,
                Event::KeyPress(e) => self.on_key(e)?,
                Event::ButtonPress(e) => self.on_button(e)?,
                Event::ButtonRelease(e) => self.on_button_release(e),
                Event::MotionNotify(e) => self.on_motion(e),
                Event::EnterNotify(e) => self.focus(e.event)?,
                Event::ClientMessage(e) => self.on_client_message(&e)?,
                Event::MappingNotify(_) => {
                    let _ = self.rebuild_keymap();
                    let _ = self.grab_keys();
                }
                _ => {}
            }
        }
    }

    // ---------- управление окнами ----------

    fn on_map_request(&mut self, win: Window) -> Result<()> {
        // Окна шелла: верхняя панель (dock), лаунчер и «О системе» (floating).
        let title = self.window_title(win).unwrap_or_default();
        let (sw, sh) = {
            let s = &self.conn.setup().roots[self.screen_num];
            (s.width_in_pixels as i32, s.height_in_pixels as i32)
        };
        if title == "xyevi-wallpaper" {
            // Клики по фону нужны WM для панорамы холста (canvas), но не мешают окну обоев.
            let _ = self.conn.change_window_attributes(
                win,
                &ChangeWindowAttributesAux::new()
                    .event_mask(EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE),
            );
            let aux = ConfigureWindowAux::new()
                .x(0)
                .y(0)
                .width(sw as u32)
                .height(sh as u32)
                .border_width(0)
                .stack_mode(StackMode::BELOW);
            self.conn.configure_window(win, &aux)?;
            self.conn.map_window(win)?;
            // Обои не принимают ввод: пустая input-форма пропускает клики мыши
            // сквозь окно обоев к корню — так работает перетаскивание холста (canvas).
            let _ = self.conn.shape_rectangles(
                SO::SET,
                SK::INPUT,
                ClipOrdering::UNSORTED,
                win,
                0,
                0,
                &[],
            );
            if !self.backgrounds.contains(&win) {
                self.backgrounds.push(win);
            }
            self.arrange()?;
            self.conn.flush()?;
            return Ok(());
        }
        if title == "xyevi-dock" {
            let _ = self.conn.change_window_attributes(
                win,
                &ChangeWindowAttributesAux::new().event_mask(EventMask::NO_EVENT),
            );
            let g = self.conn.get_geometry(win)?.reply()?;
            // Ширину дока задаёт сам шелл (101 + 56×N): не раздуваем её принудительно,
            // иначе содержимое дока перестаёт совпадать с окном и обрезается.
            let (w, h) = (
                (g.width as i32).clamp(96, sw - 24),
                (g.height as i32).max(40),
            );
            let (x, y) = ((sw - w) / 2, (sh - h - 12).max(0));
            let aux = ConfigureWindowAux::new()
                .x(x)
                .y(y)
                .width(w as u32)
                .height(h as u32)
                .border_width(0)
                .stack_mode(StackMode::ABOVE);
            self.conn.configure_window(win, &aux)?;
            self.conn.map_window(win)?;
            // Скруглённая форма окна: чёрные углы/поля вокруг стекла вырезаны.
            self.shape_round(win, w, h, 4, 20);
            self.bottom_dock = Some(win);
            self.bottom_inset = h + 22;
            self.arrange()?;
            self.conn.flush()?;
            return Ok(());
        }
        if title == "xyevi-shell" {
            let _ = self.conn.change_window_attributes(
                win,
                &ChangeWindowAttributesAux::new().event_mask(EventMask::NO_EVENT),
            );
            let g = self.conn.get_geometry(win)?.reply()?;
            let w = (g.width as i32).clamp(600, sw - 20);
            let h = if (24..=80).contains(&g.height) {
                g.height as i32
            } else {
                42
            };
            let (x, y) = ((sw - w) / 2, 6);
            let aux = ConfigureWindowAux::new()
                .x(x)
                .y(y)
                .width(w as u32)
                .height(h as u32)
                .border_width(0)
                .stack_mode(StackMode::ABOVE);
            self.conn.configure_window(win, &aux)?;
            self.conn.map_window(win)?;
            // Панель — стеклянная «капсула» без тёмных углов.
            self.shape_round(win, w, h, 0, 21);
            if !self.docks.contains(&win) {
                self.docks.push(win);
            }
            self.top_inset = y + h + 6;
            self.arrange()?;
            self.conn.flush()?;
            return Ok(());
        }
        if title == "xyevi-launcher"
            || title == "xyevi-info"
            || title == "xyevi-sidebar"
            || title == "xyevi-power"
            || title == "xyevi-hotkeys"
        {
            let _ = self.conn.change_window_attributes(
                win,
                &ChangeWindowAttributesAux::new().event_mask(
                    EventMask::ENTER_WINDOW | EventMask::FOCUS_CHANGE,
                ),
            );
            let g = self.conn.get_geometry(win)?.reply()?;
            let (w, h) = (g.width.max(160) as i32, g.height.max(100) as i32);
            let (x, y) = if title == "xyevi-launcher" {
                (((sw - w) / 2 - 70).max(12), ((sh - h) / 2 - 46).max(48))
            } else if title == "xyevi-sidebar" {
                ((sw - w - 20).max(8), (self.top_inset + 10).max(8))
            } else if title == "xyevi-power" {
                ((sw - w - 32).max(8), (self.top_inset + 4).max(8))
            } else if title == "xyevi-hotkeys" {
                (((sw - w) / 2).max(8), ((sh - h) / 2).max(8))
            } else {
                ((sw - w - 28).max(8), (sh - h - 94).max(8))
            };
            let aux = ConfigureWindowAux::new()
                .x(x)
                .y(y)
                .width(w as u32)
                .height(h as u32)
                .border_width(0)
                .stack_mode(StackMode::ABOVE);
            self.conn.configure_window(win, &aux)?;
            self.conn.map_window(win)?;
            let (ins, rad) = match title.as_str() {
                "xyevi-launcher" => (6, 20),
                "xyevi-info" => (6, 18),
                "xyevi-sidebar" => (4, 20),
                "xyevi-hotkeys" => (6, 22),
                _ => (4, 18), // xyevi-power
            };
            self.shape_round(win, w, h, ins, rad);
            if !self.floats.contains(&win) {
                self.floats.push(win);
            }
            let _ = self.conn.set_input_focus(
                InputFocus::POINTER_ROOT,
                win,
                x11rb::CURRENT_TIME,
            );
            // Переупорядочить плавающие окна: «О системе» всегда выше лаунчера.
            self.arrange()?;
            let _ = self.conn.flush();
            return Ok(());
        }

        self.conn.change_window_attributes(
            win,
            &ChangeWindowAttributesAux::new().event_mask(
                EventMask::ENTER_WINDOW
                    | EventMask::PROPERTY_CHANGE
                    | EventMask::FOCUS_CHANGE
                    | EventMask::BUTTON_PRESS
                    | EventMask::BUTTON_RELEASE,
            ),
        )?;
        self.conn.map_window(win)?;
        if !self.workspaces[self.current_ws].contains(&win) {
            self.workspaces[self.current_ws].push(win);
        }
        self.focus(win)?;
        self.arrange()?;
        self.conn.flush()?;
        Ok(())
    }

    fn on_unmap(&mut self, win: Window) -> Result<()> {
        if let Some(i) = self.docks.iter().position(|w| *w == win) {
            self.docks.remove(i);
            self.top_inset = 0;
        }
        self.floats.retain(|w| *w != win);
        self.backgrounds.retain(|w| *w != win);
        self.canvas_pos.remove(&win);
        if self.bottom_dock == Some(win) {
            self.bottom_dock = None;
            self.bottom_inset = 0;
        }
        for ws in &mut self.workspaces {
            ws.retain(|w| *w != win);
        }
        if self.focused == Some(win) {
            self.focused = None;
        }
        self.arrange()?;
        self.update_status();
        Ok(())
    }

    fn on_configure_request(&mut self, e: &ConfigureRequestEvent) -> Result<()> {
        if self.bottom_dock == Some(e.window) {
            let (sw, sh) = {
                let s = &self.conn.setup().roots[self.screen_num];
                (s.width_in_pixels as i32, s.height_in_pixels as i32)
            };
            let w = (e.width as i32).clamp(96, sw - 24);
            let h = 66i32;
            let aux = ConfigureWindowAux::new()
                .x((sw - w) / 2)
                .y((sh - h - 12).max(0))
                .width(w as u32)
                .height(h as u32)
                .border_width(0)
                .stack_mode(StackMode::ABOVE);
            self.conn.configure_window(e.window, &aux)?;
            // Ширина дока меняется динамически — обновляем скруглённую форму.
            self.shape_round(e.window, w, h, 4, 20);
            self.conn.flush()?;
            return Ok(());
        }
        if self.docks.contains(&e.window)
            || self.floats.contains(&e.window)
            || self.backgrounds.contains(&e.window)
        {
            return Ok(());
        }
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

    /// Вырезать у окна скруглённую форму через X Shape: поля и углы становятся
    /// по-настоящему прозрачными (видны обои), чёрных рамок вокруг стекла нет.
    fn shape_round(&self, win: Window, w: i32, h: i32, inset: i32, radius: i32) {
        if self
            .conn
            .extension_information(shape::X11_EXTENSION_NAME)
            .ok()
            .flatten()
            .is_none()
        {
            return;
        }
        if w < 2 * inset + 2 * radius + 2 || h < 2 * inset + 2 * radius + 2 {
            return;
        }
        let res: Result<()> = (|| {
            let pixmap = self.conn.generate_id()?;
            self.conn.create_pixmap(1, pixmap, win, w as u16, h as u16)?;
            let gc = self.conn.generate_id()?;
            self.conn.create_gc(
                gc,
                pixmap,
                &CreateGCAux::new().foreground(1u32).background(0u32),
            )?;
            let x0 = inset as i16;
            let y0 = inset as i16;
            let bw = (w - 2 * inset) as u16;
            let bh = (h - 2 * inset) as u16;
            let d = (2 * radius) as u16;
            let r = radius as i16;
            // тело: центральная полоса + горизонтальная полоса
            self.conn.poly_fill_rectangle(
                pixmap,
                gc,
                &[
                    Rectangle {
                        x: x0 + r,
                        y: y0,
                        width: bw - 2 * radius as u16,
                        height: bh,
                    },
                    Rectangle {
                        x: x0,
                        y: y0 + r,
                        width: bw,
                        height: bh - 2 * radius as u16,
                    },
                ],
            )?;
            // четыре угловые дуги (углы в 1/64° против часовой стрелки от 3 часов)
            let ax = x0 + bw as i16 - d as i16;
            let ay = y0 + bh as i16 - d as i16;
            let a = |x: i16, y: i16, start: i16| x11rb::protocol::xproto::Arc {
                x,
                y,
                width: d,
                height: d,
                angle1: start,
                angle2: 90 * 64,
            };
            self.conn.poly_fill_arc(
                pixmap,
                gc,
                &[
                    a(x0, y0, 90 * 64),
                    a(ax, y0, 0),
                    a(ax, ay, 270 * 64),
                    a(x0, ay, 180 * 64),
                ],
            )?;
            self.conn.shape_mask(SO::SET, SK::BOUNDING, win, 0, 0, pixmap)?;
            let _ = self.conn.free_gc(gc);
            let _ = self.conn.free_pixmap(pixmap);
            self.conn.flush()?;
            Ok(())
        })();
        if let Err(e) = res {
            let _ = self.conn.flush();
            eprintln!("shape_round: {e}");
        }
    }

    fn on_button(&mut self, e: ButtonPressEvent) -> Result<()> {
        // Клик по окну (в т.ч. по рамке) — фокус.
        if e.detail == 1 {
            self.focus(e.event)?;
            // Холст (canvas): зажать ЛКМ и тянуть — панорама камеры.
            // Клики по панели/доку/плавающим окнам шелла холст не двигают.
            if self.mode == Mode::Canvas
                && (e.event == self.root || self.backgrounds.contains(&e.event))
            {
                if let Ok(cookie) = self.conn.query_pointer(self.root) {
                    if let Ok(r) = cookie.reply() {
                        self.canvas_drag = Some((r.root_x, r.root_y));
                    }
                }
                // Захватываем указатель: окна клиентов (winit) сами слушают движение
                // мыши, поэтому без grab события MotionNotify до WM не доходят.
                let _ = self.conn.grab_pointer(
                    false,
                    self.root,
                    EventMask::BUTTON_MOTION | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                    x11rb::NONE,
                    x11rb::NONE,
                    x11rb::CURRENT_TIME,
                );
                let _ = self.conn.flush();
            }
        }
        Ok(())
    }

    fn on_button_release(&mut self, e: ButtonReleaseEvent) {
        if e.detail == 1 && self.canvas_drag.take().is_some() {
            let _ = self.conn.ungrab_pointer(x11rb::CURRENT_TIME);
            let _ = self.conn.flush();
        }
    }

    fn on_motion(&mut self, e: MotionNotifyEvent) {
        if self.mode != Mode::Canvas {
            self.canvas_drag = None;
            return;
        }
        if let Some((lx, ly)) = self.canvas_drag {
            let dx = e.root_x as i32 - lx as i32;
            let dy = e.root_y as i32 - ly as i32;
            if dx != 0 || dy != 0 {
                self.canvas_drag = Some((e.root_x, e.root_y));
                // Контент следует за курсором: экранный сдвиг переводим в мировые координаты.
                let wx = (dx as f32 / self.canvas_zoom).round() as i32;
                let wy = (dy as f32 / self.canvas_zoom).round() as i32;
                self.camera_x -= wx;
                self.camera_y -= wy;
                self.overview_prev = None;
                let _ = self.arrange();
            }
        }
    }

    /// Команда от шелла через IPC (передана как ClientMessage).
    fn on_client_message(&mut self, e: &ClientMessageEvent) -> Result<()> {
        if e.type_ != self.cmd_atom {
            return Ok(());
        }
        let code = e.data.as_data32()[0];
        let arg = e.data.as_data32()[1];
        match code {
            info::cmd::SET_MODE => {
                let m = match arg {
                    1 => Mode::Canvas,
                    2 => Mode::Scroll,
                    _ => Mode::Tiling,
                };
                self.set_mode(m);
            }
            info::cmd::WORKSPACE => self.switch_workspace(arg),
            info::cmd::FOCUS_WINDOW => self.focus_index(arg),
            info::cmd::RELOAD => self.reload()?,
            info::cmd::QUIT => std::process::exit(0),
            _ => {}
        }
        Ok(())
    }

    /// Сделать окно активным (фокус ввода + подсветка рамки).
    fn focus(&mut self, win: Window) -> Result<()> {
        if self.docks.contains(&win)
            || self.backgrounds.contains(&win)
            || self.bottom_dock == Some(win)
        {
            return Ok(());
        }
        if self.focused == Some(win) {
            return Ok(());
        }
        let active = parse_hex(&self.config.colors.active);
        let inactive = parse_hex(&self.config.colors.inactive);
        // Перекрасить рамки всех окон.
        for ws in self.workspaces.clone() {
            for w in ws {
                let color = if w == win { active } else { inactive };
                let _ = self.conn.change_window_attributes(
                    w,
                    &ChangeWindowAttributesAux::new().border_pixel(color),
                );
                let _ = self.conn.configure_window(
                    w,
                    &ConfigureWindowAux::new().border_width(self.config.border),
                );
            }
        }
        let _ = self.conn.set_input_focus(InputFocus::POINTER_ROOT, win, x11rb::CURRENT_TIME);
        let _ = self.conn.change_property32(
            PropMode::REPLACE,
            self.root,
            self.net_active_window,
            AtomEnum::WINDOW,
            &[win],
        );
        self.focused = Some(win);
        self.update_status();
        self.conn.flush()?;
        Ok(())
    }

    // ---------- действия ----------

    fn on_key(&mut self, e: KeyPressEvent) -> Result<()> {
        let state = e.state & KeyButMask::from(RELEVANT);
        let keycode = e.detail;
        // Бесконечный холст: Super+стрелки/HJKL — панорама, +Shift — двигать окно,
        // Super+= / Super+- — зум, Super+O — обзор всех окон.
        if self.mode == Mode::Canvas {
            let raw = u16::from(e.state);
            let shift = (raw & XMOD_SHIFT) != 0;
            let mod4 = (raw & XMOD_MOD4) != 0;
            if mod4 {
                let kc = |n: &str| self.name_to_keycode.get(n).copied().unwrap_or(0);
                let left = keycode == kc("left") || keycode == kc("h");
                let right = keycode == kc("right") || keycode == kc("l");
                let up = keycode == kc("up") || keycode == kc("k");
                let down = keycode == kc("down") || keycode == kc("j");
                if left || right || up || down {
                    let dx = if left { -1 } else if right { 1 } else { 0 };
                    let dy = if up { -1 } else if down { 1 } else { 0 };
                    if shift {
                        self.move_focused_canvas(dx * 90, dy * 90);
                    } else {
                        self.pan_canvas(dx * 200, dy * 200);
                    }
                    return Ok(());
                }
                if keycode == kc("equal") || keycode == kc("plus") {
                    self.zoom_canvas(1.12);
                    return Ok(());
                }
                if keycode == kc("minus") {
                    self.zoom_canvas(1.0 / 1.12);
                    return Ok(());
                }
                if keycode == kc("o") {
                    self.overview_canvas();
                    return Ok(());
                }
            }
        }
        let action = self
            .config
            .binds
            .iter()
            .find(|b| {
                self.name_to_keycode.get(&lc(&b.key)) == Some(&keycode)
                    && req_xmods(b.mods) == u16::from(state)
            })
            .map(|b| b.action.clone());
        if let Some(action) = action {
            self.dispatch(action)?;
        }
        Ok(())
    }

    fn dispatch(&mut self, action: Action) -> Result<()> {
        match action {
            Action::Spawn(cmd) => {
                let _ = std::process::Command::new("sh").arg("-c").arg(&cmd).spawn();
            }
            Action::CloseWindow => {
                if let Some(w) = self.focused {
                    self.close_window(w)?;
                }
            }
            Action::FocusNext => self.cycle_focus(true),
            Action::FocusPrev => self.cycle_focus(false),
            Action::MoveNext => self.swap(true),
            Action::MovePrev => self.swap(false),
            Action::Workspace(n) => self.switch_workspace(n),
            Action::MoveToWorkspace(n) => self.move_to_workspace(n)?,
            Action::SetMode(m) => self.set_mode(m),
            Action::Reload => self.reload()?,
            Action::Quit => std::process::exit(0),
        }
        Ok(())
    }

    fn close_window(&mut self, win: Window) -> Result<()> {
        // Вежливо: WM_DELETE_WINDOW, если поддерживается.
        let client_msg = ClientMessageEvent::new(32, win, self.wm_protocols, [self.wm_delete, 0, 0, 0, 0]);
        let _ = self.conn.send_event(
            false,
            win,
            EventMask::NO_EVENT,
            client_msg,
        );
        self.conn.flush()?;
        Ok(())
    }

    fn focus_index(&mut self, idx: u32) {
        let ws = self.workspaces[self.current_ws].clone();
        if let Some(w) = ws.get(idx as usize) {
            let _ = self.focus(*w);
        }
    }

    fn cycle_focus(&mut self, forward: bool) {
        let ws = &self.workspaces[self.current_ws];
        if ws.is_empty() {
            return;
        }
        let cur = self
            .focused
            .and_then(|f| ws.iter().position(|w| *w == f))
            .unwrap_or(0);
        let n = ws.len();
        let next = if forward {
            (cur + 1) % n
        } else {
            (cur + n - 1) % n
        };
        let win = ws[next];
        let _ = self.focus(win);
    }

    fn swap(&mut self, forward: bool) {
        let ws = &mut self.workspaces[self.current_ws];
        if ws.len() < 2 {
            return;
        }
        let cur = self
            .focused
            .and_then(|f| ws.iter().position(|w| *w == f))
            .unwrap_or(0);
        let n = ws.len();
        let other = if forward { (cur + 1) % n } else { (cur + n - 1) % n };
        ws.swap(cur, other);
        let _ = self.arrange();
    }

    fn switch_workspace(&mut self, n: u32) {
        let idx = (n as usize).saturating_sub(1);
        if idx >= self.workspaces.len() || idx == self.current_ws {
            return;
        }
        // Скрыть окна текущего, показать целевого.
        for w in &self.workspaces[self.current_ws] {
            let _ = self.conn.unmap_window(*w);
        }
        self.current_ws = idx;
        for w in &self.workspaces[self.current_ws] {
            let _ = self.conn.map_window(*w);
        }
        self.focused = None;
        let _ = self.arrange();
        self.update_status();
        let _ = self.conn.flush();
    }

    fn move_to_workspace(&mut self, n: u32) -> Result<()> {
        let idx = (n as usize).saturating_sub(1);
        if idx >= self.workspaces.len() || idx == self.current_ws {
            return Ok(());
        }
        if let Some(win) = self.focused {
            self.workspaces[self.current_ws].retain(|w| *w != win);
            self.workspaces[idx].push(win);
            let _ = self.conn.unmap_window(win);
            self.focused = None;
            self.arrange()?;
            self.update_status();
        }
        Ok(())
    }

    fn set_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            println!("xyevi: режим -> {}", mode.as_str());
            let _ = self.arrange();
            self.update_status();
        }
    }

    fn reload(&mut self) -> Result<()> {
        if let Ok(cfg) = XyeviConfig::load() {
            self.config = cfg;
            self.rebuild_keymap()?;
            self.grab_keys()?;
            let _ = self.arrange();
            println!("xyevi: конфиг перезагружен");
        }
        Ok(())
    }

    // ---------- раскладка ----------

    fn arrange(&mut self) -> Result<()> {
        let (sw, sh) = {
            let s = &self.conn.setup().roots[self.screen_num];
            (s.width_in_pixels, s.height_in_pixels)
        };
        let inset = (self.top_inset.max(0) + self.bottom_inset.max(0)) as u16;
        let geom = Geometry {
            x: 0,
            y: self.top_inset,
            width: sw,
            height: sh.saturating_sub(inset),
        };
        let params = LayoutParams {
            gaps_inner: self.config.gaps_inner,
            gaps_outer: self.config.gaps_outer,
            master_factor: self.config.master_factor,
            smart_gaps: self.config.smart_gaps,
        };
        let windows = self.workspaces[self.current_ws].clone();
        let bw = self.config.border;
        if self.mode == Mode::Canvas {
            // Бесконечный 2D-холст: мировые координаты окон + камера + зум.
            let area_w = sw as i32;
            let area_h = sh as i32 - self.top_inset - self.bottom_inset;
            let base_w = ((area_w as f32) * 0.68).round().clamp(520.0, 900.0) as i32;
            let base_h = ((area_h as f32) * 0.74).round().clamp(360.0, 580.0) as i32;
            if !self.canvas_init && !windows.is_empty() {
                self.camera_x = -((area_w - base_w) / 2);
                self.camera_y = -((area_h - base_h) / 2);
                self.canvas_init = true;
            }
            for win in &windows {
                let pos = self.ensure_canvas_pos(*win, base_w, base_h);
                let sx = ((pos.0 - self.camera_x) as f32 * self.canvas_zoom).round() as i32;
                let sy = self.top_inset
                    + ((pos.1 - self.camera_y) as f32 * self.canvas_zoom).round() as i32;
                let ww = (base_w as f32 * self.canvas_zoom).round().max(120.0) as u32;
                let hh = (base_h as f32 * self.canvas_zoom).round().max(90.0) as u32;
                let aux = ConfigureWindowAux::new()
                    .x(sx)
                    .y(sy)
                    .width(ww)
                    .height(hh)
                    .border_width(bw);
                self.conn.configure_window(*win, &aux)?;
            }
        } else {
            let rects = layout::arrange(self.mode, &geom, windows.len(), &params);
            for (win, r) in windows.iter().zip(rects.iter()) {
                let aux = ConfigureWindowAux::new()
                    .x(r.x)
                    .y(r.y)
                    .width(r.w)
                    .height(r.h)
                    .border_width(bw);
                self.conn.configure_window(*win, &aux)?;
            }
        }
        // Обои — всегда в самом низу.
        for w in self.backgrounds.clone() {
            let _ = self.conn.configure_window(
                w,
                &ConfigureWindowAux::new()
                    .x(0)
                    .y(0)
                    .width(sw as u32)
                    .height(sh as u32)
                    .border_width(0)
                    .stack_mode(StackMode::BELOW),
            );
        }
        // Плавающие окна шелла и док — всегда поверх тайлов; «О системе» — выше лаунчера.
        let fl = self.floats.clone();
        let is_t = |w: &Window, t: &str| self.window_title(*w).as_deref() == Some(t);
        let mut order: Vec<Window> = fl
            .iter()
            .filter(|w| {
                !is_t(w, "xyevi-info") && !is_t(w, "xyevi-sidebar") && !is_t(w, "xyevi-power")
                    && !is_t(w, "xyevi-hotkeys")
            })
            .cloned()
            .collect();
        order.extend(fl.iter().filter(|w| is_t(w, "xyevi-info")).cloned());
        order.extend(fl.iter().filter(|w| is_t(w, "xyevi-sidebar")).cloned());
        order.extend(fl.iter().filter(|w| is_t(w, "xyevi-power")).cloned());
        order.extend(fl.iter().filter(|w| is_t(w, "xyevi-hotkeys")).cloned());
        for w in order {
            let _ = self.conn.configure_window(
                w,
                &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
            );
        }
        for w in self.docks.clone() {
            if let Ok(cookie) = self.conn.get_geometry(w) {
                if let Ok(g) = cookie.reply() {
                    let dw = g.width as i32;
                    let dh = g.height as i32;
                    let _ = self.conn.configure_window(
                        w,
                        &ConfigureWindowAux::new()
                            .x(((sw as i32 - dw) / 2).max(0))
                            .y(6)
                            .width(g.width as u32)
                            .height(g.height as u32)
                            .border_width(0)
                            .stack_mode(StackMode::ABOVE),
                    );
                }
            }
        }
        if let Some(w) = self.bottom_dock {
            if let Ok(cookie) = self.conn.get_geometry(w) {
                if let Ok(g) = cookie.reply() {
                    let dw = g.width as i32;
                    let dh = g.height as i32;
                    let _ = self.conn.configure_window(
                        w,
                        &ConfigureWindowAux::new()
                            .x((sw as i32 - dw) / 2)
                            .y((sh as i32 - dh - 12).max(0))
                            .width(g.width as u32)
                            .height(g.height as u32)
                            .border_width(0)
                            .stack_mode(StackMode::ABOVE),
                    );
                }
            }
        }
        self.conn.flush()?;
        self.update_status();
        Ok(())
    }

    // ---------- клавиатура ----------

    /// Построить карту «имя клавиши -> keycode» из раскладки X.
    fn rebuild_keymap(&mut self) -> Result<()> {
        let setup = self.conn.setup();
        let min = setup.min_keycode;
        let max = setup.max_keycode;
        let count = max - min + 1;
        let reply = self.conn.get_keyboard_mapping(min, count)?.reply()?;
        let per = reply.keysyms_per_keycode as usize;
        let mut map = HashMap::new();
        for (i, chunk) in reply.keysyms.chunks(per.max(1)).enumerate() {
            let keycode = min + i as u8;
            for ks in chunk {
                let name = keysym_name(*ks);
                if let Some(name) = name {
                    map.entry(lc(&name)).or_insert(keycode);
                }
            }
        }
        self.name_to_keycode = map;
        Ok(())
    }

    /// Захватить все комбинации из конфига.
    fn grab_keys(&mut self) -> Result<()> {
        let root = self.root;
        let lock_variants = [0u16, XMOD_LOCK, XMOD_MOD2, XMOD_LOCK | XMOD_MOD2];
        for bind in &self.config.binds {
            let keycode = match self.name_to_keycode.get(&lc(&bind.key)) {
                Some(k) => *k,
                None => continue,
            };
            let base = req_xmods(bind.mods);
            for extra in lock_variants {
                let _ = self.conn.grab_key(
                    false,
                    root,
                    x11rb::protocol::xproto::ModMask::from(base | extra),
                    keycode,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                );
            }
        }
        // Клавиши бесконечного холста (Super + ...).
        for name in [
            "left", "right", "up", "down", "h", "j", "k", "l", "equal", "plus", "minus", "o",
        ] {
            if let Some(kc) = self.name_to_keycode.get(name).copied() {
                for extra in lock_variants {
                    let _ = self.conn.grab_key(
                        false,
                        root,
                        x11rb::protocol::xproto::ModMask::from(XMOD_MOD4 | extra),
                        kc,
                        GrabMode::ASYNC,
                        GrabMode::ASYNC,
                    );
                }
            }
        }
        self.conn.flush()?;
        Ok(())
    }

    // ---------- бесконечный холст (DriftWM-style) ----------

    fn canvas_base_size(&self) -> (i32, i32) {
        let s = &self.conn.setup().roots[self.screen_num];
        let area_w = s.width_in_pixels as i32;
        let area_h = s.height_in_pixels as i32 - self.top_inset - self.bottom_inset;
        let bw = ((area_w as f32) * 0.68).round().clamp(520.0, 900.0) as i32;
        let bh = ((area_h as f32) * 0.74).round().clamp(360.0, 580.0) as i32;
        (bw, bh)
    }

    fn ensure_canvas_pos(&mut self, win: Window, base_w: i32, base_h: i32) -> (i32, i32) {
        if let Some(p) = self.canvas_pos.get(&win) {
            return *p;
        }
        let p = spiral_pos(self.canvas_counter, base_w + 48, base_h + 48);
        self.canvas_counter += 1;
        self.canvas_pos.insert(win, p);
        p
    }

    fn pan_canvas(&mut self, dx: i32, dy: i32) {
        self.camera_x += dx;
        self.camera_y += dy;
        self.overview_prev = None;
        let _ = self.arrange();
    }

    fn move_focused_canvas(&mut self, dx: i32, dy: i32) {
        if let Some(w) = self.focused {
            let (bw, bh) = self.canvas_base_size();
            let p = self.ensure_canvas_pos(w, bw, bh);
            self.canvas_pos.insert(w, (p.0 + dx, p.1 + dy));
            self.overview_prev = None;
            let _ = self.arrange();
        }
    }

    fn zoom_canvas(&mut self, factor: f32) {
        self.canvas_zoom = (self.canvas_zoom * factor).clamp(0.25, 1.6);
        self.overview_prev = None;
        let _ = self.arrange();
    }

    fn overview_canvas(&mut self) {
        if let Some((cx, cy, z)) = self.overview_prev.take() {
            self.camera_x = cx;
            self.camera_y = cy;
            self.canvas_zoom = z;
            let _ = self.arrange();
            return;
        }
        let ws = self.workspaces[self.current_ws].clone();
        if ws.is_empty() {
            return;
        }
        let (bw, bh) = self.canvas_base_size();
        let (sw, sh) = {
            let s = &self.conn.setup().roots[self.screen_num];
            (s.width_in_pixels as i32, s.height_in_pixels as i32)
        };
        let area_w = sw;
        let area_h = (sh - self.top_inset - self.bottom_inset).max(100);
        let mut minx = i32::MAX;
        let mut miny = i32::MAX;
        let mut maxx = i32::MIN;
        let mut maxy = i32::MIN;
        for w in ws {
            let p = self.ensure_canvas_pos(w, bw, bh);
            minx = minx.min(p.0);
            miny = miny.min(p.1);
            maxx = maxx.max(p.0 + bw);
            maxy = maxy.max(p.1 + bh);
        }
        let bbox_w = (maxx - minx).max(1) as f32;
        let bbox_h = (maxy - miny).max(1) as f32;
        let z = ((area_w as f32 - 80.0) / bbox_w)
            .min((area_h as f32 - 80.0) / bbox_h)
            .min(1.0)
            .clamp(0.25, 1.0);
        self.overview_prev = Some((self.camera_x, self.camera_y, self.canvas_zoom));
        self.canvas_zoom = z;
        self.camera_x = minx - (((area_w as f32 / z) - bbox_w) / 2.0).round() as i32;
        self.camera_y = miny - (((area_h as f32 / z) - bbox_h) / 2.0).round() as i32;
        let _ = self.arrange();
    }

    // ---------- статус ----------

    fn update_status(&self) {
        if let Ok(mut s) = self.status.lock() {
            s.mode = self.mode.as_str().to_string();
            s.workspace = (self.current_ws + 1) as u32;
            s.workspaces = self.workspaces.len() as u32;
            s.windows = self.workspaces[self.current_ws].len();
            s.focused = self.focused.and_then(|w| self.window_title(w));
            s.tasks = self.workspaces[self.current_ws]
                .iter()
                .filter_map(|w| self.window_title(*w))
                .collect();
        }
    }

    fn window_title(&self, win: Window) -> Option<String> {
        // _NET_WM_NAME (UTF8), затем WM_NAME.
        let reply = self
            .conn
            .get_property(false, win, self.net_wm_name, AtomEnum::ANY, 0, 1024)
            .ok()?
            .reply()
            .ok()?;
        if !reply.value.is_empty() {
            return Some(String::from_utf8_lossy(&reply.value).into_owned());
        }
        let reply = self
            .conn
            .get_property(false, win, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 1024)
            .ok()?
            .reply()
            .ok()?;
        if !reply.value.is_empty() {
            return Some(String::from_utf8_lossy(&reply.value).into_owned());
        }
        None
    }
}

fn lc(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// Позиция i-го окна на бесконечном холсте (спираль вокруг начала координат).
fn spiral_pos(i: usize, step_x: i32, step_y: i32) -> (i32, i32) {
    let mut x = 0i32;
    let mut y = 0i32;
    let mut dx = 1i32;
    let mut dy = 0i32;
    let mut seg = 1usize;
    let mut k = 0usize;
    let mut count = 0usize;
    while count < i {
        x += dx;
        y += dy;
        count += 1;
        k += 1;
        if k == seg {
            k = 0;
            let tmp = dx;
            dx = -dy;
            dy = tmp;
            if dy == 0 {
                seg += 1;
            }
        }
    }
    (x * step_x, y * step_y)
}

/// Требуемые xproto-биты модификаторов для привязки.
fn req_xmods(m: ModMask) -> u16 {
    let mut x = 0u16;
    if m.contains(ModMask::SHIFT) {
        x |= XMOD_SHIFT;
    }
    if m.contains(ModMask::CTRL) {
        x |= XMOD_CTRL;
    }
    if m.contains(ModMask::ALT) {
        x |= XMOD_MOD1;
    }
    if m.contains(ModMask::SUPER) {
        x |= XMOD_MOD4;
    }
    x
}

/// Разобрать `#RRGGBB` в пиксель (для TrueColor визуала).
fn parse_hex(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0)
}

/// Имя keysym → человекочитаемое имя для сопоставления с конфигом.
fn keysym_name(ks: u32) -> Option<String> {
    // Печатная латиница/цифры/знаки.
    if (0x20..=0x7e).contains(&ks) {
        return Some((ks as u8 as char).to_string());
    }
    let name = match ks {
        0xff0d => "Return",
        0xff1b => "Escape",
        0xff09 => "Tab",
        0x0020 => "space",
        0xff08 => "BackSpace",
        0xffff => "Delete",
        0xff51 => "Left",
        0xff52 => "Up",
        0xff53 => "Right",
        0xff54 => "Down",
        0xff50 => "Home",
        0xff57 => "End",
        0xff55 => "Page_Up",
        0xff56 => "Page_Down",
        0xff63 => "Insert",
        0xff61 => "Print",
        0xffbe => "F1",
        0xffbf => "F2",
        0xffc0 => "F3",
        0xffc1 => "F4",
        0xffc2 => "F5",
        0xffc3 => "F6",
        0xffc4 => "F7",
        0xffc5 => "F8",
        0xffc6 => "F9",
        0xffc7 => "F10",
        0xffc8 => "F11",
        0xffc9 => "F12",
        _ => return None,
    };
    Some(name.to_string())
}

fn main() -> Result<()> {
    let mut wm = Wm::new()?;
    wm.run()
}
