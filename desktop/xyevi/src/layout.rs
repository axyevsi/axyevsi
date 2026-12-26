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

/// Параметры раскладки.
#[derive(Debug, Clone, Copy)]
pub struct LayoutParams {
    pub gaps_inner: u32,
    pub gaps_outer: u32,
    pub master_factor: f64,
    pub smart_gaps: bool,
}

impl Default for LayoutParams {
    fn default() -> Self {
        LayoutParams {
            gaps_inner: 8,
            gaps_outer: 12,
            master_factor: 0.6,
            smart_gaps: true,
        }
    }
}

/// Вычислить прямоугольники для `n` окон в текущем режиме.
pub fn arrange(mode: Mode, area: &Geometry, n: usize, p: &LayoutParams) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    // smart_gaps: убираем внешние отступы, если окно одно.
    let outer = if p.smart_gaps && n == 1 { 0 } else { p.gaps_outer as i32 };
    match mode {
        Mode::Tiling => tiling(area, n, p.gaps_inner as i32, outer, p.master_factor),
        Mode::Scroll => scroll(area, n, p.gaps_inner as i32, outer),
        Mode::Canvas => canvas(area, n, p.gaps_inner as i32, outer),
    }
}

fn tiling(area: &Geometry, n: usize, gi: i32, go: i32, master_factor: f64) -> Vec<Rect> {
    let x = area.x + go;
    let y = area.y + go;
    let w = area.width as i32 - 2 * go;
    let h = area.height as i32 - 2 * go;
    if n == 1 {
        return vec![Rect { x, y, w: w.max(1) as u32, h: h.max(1) as u32 }];
    }
    let master_w = (w as f64 * master_factor) as i32;
    let mut rects = Vec::with_capacity(n);
    rects.push(Rect { x, y, w: (master_w - gi / 2).max(1) as u32, h: h.max(1) as u32 });
    let sx = x + master_w + gi / 2;
    let sw = w - master_w - gi / 2;
    let stack_n = (n - 1) as i32;
    let each = (h - gi * (stack_n - 1)).max(1) / stack_n;
    for i in 0..(n - 1) {
        rects.push(Rect {
            x: sx,
            y: y + i as i32 * (each + gi),
            w: sw.max(1) as u32,
            h: each.max(1) as u32,
        });
    }
    rects
}

fn scroll(area: &Geometry, n: usize, gi: i32, go: i32) -> Vec<Rect> {
    // Niri-style: колонки фиксированной ширины (60% экрана), идущие слева направо.
    let col_w = (area.width as i32 * 3) / 5;
    let h = area.height as i32 - 2 * go;
    let mut rects = Vec::with_capacity(n);
    for i in 0..n {
        rects.push(Rect {
            x: area.x + go + i as i32 * (col_w + gi),
            y: area.y + go,
            w: (col_w - gi).max(1) as u32,
            h: h.max(1) as u32,
        });
    }
    rects
}

fn canvas(area: &Geometry, n: usize, gi: i32, go: i32) -> Vec<Rect> {
    // Бесконечный холст: окна расставляются каскадом по свободной сетке.
    let w = ((area.width as i32) / 3).max(200);
    let h = ((area.height as i32) / 2).max(150);
    let cols = ((area.width as i32) / (w + gi)).max(1);
    let mut rects = Vec::with_capacity(n);
    for i in 0..n {
        let cx = (i as i32) % cols;
        let cy = (i as i32) / cols;
        rects.push(Rect {
            x: area.x + go + cx * (w + gi),
            y: area.y + go + cy * (h + gi),
            w: w as u32,
            h: h as u32,
        });
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Geometry {
        Geometry { x: 0, y: 0, width: 1600, height: 900 }
    }

    #[test]
    fn tiling_one_window_fills() {
        let p = LayoutParams { smart_gaps: true, ..Default::default() };
        let r = arrange(Mode::Tiling, &area(), 1, &p);
        assert_eq!(r.len(), 1);
        // smart_gaps: одиночное окно без внешних отступов.
        assert_eq!(r[0].x, 0);
        assert_eq!(r[0].w, 1600);
    }

    #[test]
    fn tiling_master_and_stack() {
        let p = LayoutParams::default();
        let r = arrange(Mode::Tiling, &area(), 3, &p);
        assert_eq!(r.len(), 3);
        // master шире остальных.
        assert!(r[0].w > r[1].w);
    }

    #[test]
    fn scroll_columns_advance_x() {
        let p = LayoutParams::default();
        let r = arrange(Mode::Scroll, &area(), 3, &p);
        assert_eq!(r.len(), 3);
        assert!(r[1].x > r[0].x);
        assert!(r[2].x > r[1].x);
    }

    #[test]
    fn canvas_grid_wraps() {
        let p = LayoutParams::default();
        let r = arrange(Mode::Canvas, &area(), 5, &p);
        assert_eq!(r.len(), 5);
        // хотя бы один во втором ряду.
        assert!(r.iter().any(|q| q.y > 20));
    }
}
