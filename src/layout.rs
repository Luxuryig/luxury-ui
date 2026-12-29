use crate::model::{Align, Edge, Length, Rect, Surface};

fn along(a: Align, start: f32, total: f32, size: f32, offset: f32) -> f32 {
    match a {
        Align::Start => start + offset,
        Align::Center => start + (total - size) / 2.0 + offset,
        Align::End => start + total - size - offset,
    }
}

pub fn place(s: &Surface, screen: Rect, natural: (f32, f32)) -> Rect {
    if !s.is_edge() {
        let (w, h) = (s.width.min(screen.w), s.height.min(screen.h));
        let x = along(s.anchor_x, screen.x, screen.w, w, s.offset_x);
        let y = along(s.anchor_y, screen.y, screen.h, h, s.offset_y);
        return Rect::new(
            x.clamp(screen.x, (screen.right() - w).max(screen.x)),
            y.clamp(screen.y, (screen.bottom() - h).max(screen.y)),
            w,
            h,
        );
    }
    let vertical = s.vertical();
    let (start, total) = if vertical { (screen.y, screen.h) } else { (screen.x, screen.w) };
    let full = (total - 2.0 * s.side_gap).max(s.thickness);
    let (len, at) = match s.length {
        Length::Fill => (full, along(Align::Center, start, total, full, 0.0)),
        Length::Fit => {
            let len = (if vertical { natural.1 } else { natural.0 }).max(s.thickness).min(full);
            let offset = if s.align == Align::Center { 0.0 } else { s.side_gap };
            (len, along(s.align, start, total, len, offset))
        }
    };
    let t = s.thickness;
    match s.edge {
        Edge::Top => Rect::new(at, screen.y + s.edge_gap, len, t),
        Edge::Bottom => Rect::new(at, screen.bottom() - s.edge_gap - t, len, t),
        Edge::Left => Rect::new(screen.x + s.edge_gap, at, t, len),
        Edge::Right => Rect::new(screen.right() - s.edge_gap - t, at, t, len),
    }
}

pub fn set_widget_position(s: &mut Surface, screen: Rect, x: f32, y: f32) {
    let anchor = |pos: f32, size: f32, total: f32| {
        let pos = pos.clamp(0.0, (total - size).max(0.0));
        let mid = (pos + size / 2.0) / total;
        if mid < 0.36 {
            (Align::Start, pos.round())
        } else if mid > 0.64 {
            (Align::End, (total - size - pos).round())
        } else {
            (Align::Center, (pos - (total - size) / 2.0).round())
        }
    };
    (s.anchor_x, s.offset_x) = anchor(x - screen.x, s.width, screen.w);
    (s.anchor_y, s.offset_y) = anchor(y - screen.y, s.height, screen.h);
}

pub fn nearest_edge(screen: Rect, x: f32, y: f32) -> Edge {
    let (l, t) = ((x - screen.x) / screen.w, (y - screen.y) / screen.h);
    [(t, Edge::Top), (1.0 - t, Edge::Bottom), (l, Edge::Left), (1.0 - l, Edge::Right)]
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(Edge::Top, |e| e.1)
}
