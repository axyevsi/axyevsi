//! Раскладки окон для трёх режимов xyevi.

/// Режим работы оконного менеджера.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Обычный тайлинг («оконник»): master + stack.
    Tiling,
    /// Бесконечный 2D-холст.
    Canvas,
    /// Niri-style: горизонтальная прокрутка колонок.
    Scroll,
}

impl Mode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Mode::Tiling => "tiling",
            Mode::Canvas => "canvas",
            Mode::Scroll => "scroll",
        }
    }
}

/// Прямоугольник окна в пикселях.
#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct Geometry {
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
}

/// Вычислить прямоугольники для `n` окон в текущем режиме.
pub fn arrange(mode: Mode, area: &Geometry, n: usize, gaps: u32) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    match mode {
        Mode::Tiling => tiling(area, n, gaps),
        Mode::Scroll => scroll(area, n, gaps),
        Mode::Canvas => canvas(area, n, gaps),
    }
}

fn tiling(area: &Geometry, n: usize, gaps: u32) -> Vec<Rect> {
    let g = gaps as i32;
    let x = area.x + g;
    let y = area.y + g;
    let w = area.width as i32 - 2 * g;
    let h = area.height as i32 - 2 * g;
    if n == 1 {
        return vec![Rect { x, y, w: w.max(1) as u32, h: h.max(1) as u32 }];
    }
    // master = 60%, stack = остальные справа.
    let master_w = (w as f64 * 0.6) as i32;
    let mut rects = Vec::with_capacity(n);
    rects.push(Rect { x, y, w: (master_w - g).max(1) as u32, h: h.max(1) as u32 });
    let sx = x + master_w;
    let sw = w - master_w;
    let stack_n = (n - 1) as i32;
    let each = (h - g * (stack_n - 1)).max(1) / stack_n;
    for i in 0..(n - 1) {
        rects.push(Rect {
            x: sx,
            y: y + i as i32 * (each + g),
            w: (sw - g).max(1) as u32,
            h: each.max(1) as u32,
        });
    }
    rects
}

fn scroll(area: &Geometry, n: usize, gaps: u32) -> Vec<Rect> {
    // Niri-style: колонки фиксированной ширины, идущие слева направо.
    let g = gaps as i32;
    let col_w = (area.width as i32 * 2) / 3;
    let h = area.height as i32 - 2 * g;
    let mut rects = Vec::with_capacity(n);
    for i in 0..n {
        rects.push(Rect {
            x: area.x + g + i as i32 * (col_w + g),
            y: area.y + g,
            w: (col_w - g).max(1) as u32,
            h: h.max(1) as u32,
        });
    }
    rects
}

fn canvas(area: &Geometry, n: usize, gaps: u32) -> Vec<Rect> {
    // Бесконечный холст: окна расставляются каскадом по свободной сетке.
    let g = gaps as i32;
    let w = ((area.width as i32) / 3).max(200);
    let h = ((area.height as i32) / 2).max(150);
    let cols = ((area.width as i32) / (w + g)).max(1);
    let mut rects = Vec::with_capacity(n);
    for i in 0..n {
        let cx = (i as i32) % cols;
        let cy = (i as i32) / cols;
        rects.push(Rect {
            x: area.x + g + cx * (w + g),
            y: area.y + g + cy * (h + g),
            w: w as u32,
            h: h as u32,
        });
    }
    rects
}
