//! Pattern maker: repeat a motif (the selected objects) as a grid or tile
//! pattern, along the edge of a box, or along a curve, as the decorative
//! panels of laser and CNC work are made (jali screens, borders, bands).
//! Each copy is a new object of the motif, moved (and turned, along a
//! curve) into place; one undo step "Pattern Maker". The motif itself stays.
//!
//! Layouts:
//! - Grid: columns and rows of copies with a gap between them; "half drop"
//!   shifts every second row by half a cell, for brick and diamond tiles.
//! - Border: copies along the edges of the selection's box, one spacing
//!   apart, so a motif makes a frame.
//! - Along curve: copies one spacing apart along the open curve chosen with
//!   the motif (or along the box when none), turned to follow the curve when
//!   "Turn to the curve" is on.
//!
//! Convert to curves for the finished pattern is Object > Convert Outline to
//! Object. See docs/behavior/pattern-maker.md.

use tracedraw_core::geometry::{Affine, Point, Rect, Vec2};
use tracedraw_core::{Command, Shape, ShapeKind};

/// The most copies one pattern makes.
pub const MAX_COPIES: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    #[default]
    Grid,
    Border,
    AlongCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub layout: Layout,
    pub columns: u32,
    pub rows: u32,
    /// Space between copies across a row or a column, mm.
    pub gap: f64,
    pub half_drop: bool,
    /// Distance between copies along a border or a curve, mm.
    pub spacing: f64,
    pub turn_to_curve: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            layout: Layout::Grid,
            columns: 4,
            rows: 4,
            gap: 2.0,
            half_drop: false,
            spacing: 20.0,
            turn_to_curve: true,
        }
    }
}

fn ok(r: &Rect) -> bool {
    [r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite()) && r.x1 > r.x0 && r.y1 > r.y0
}

/// Centres of a grid of `s.columns` by `s.rows` copies of a motif `w` by
/// `h` mm, starting at the top left of `b`; with half drop every second
/// row starts half a cell right.
pub fn grid_centres(b: Rect, w: f64, h: f64, s: &Settings) -> Vec<Point> {
    let mut out = Vec::new();
    if !ok(&b) || !(w > 0.0 && h > 0.0) || s.columns == 0 || s.rows == 0 {
        return out;
    }
    let (px, py) = (w + s.gap.max(0.0), h + s.gap.max(0.0));
    for j in 0..s.rows {
        let shift = if s.half_drop && j % 2 == 1 { px / 2.0 } else { 0.0 };
        for i in 0..s.columns {
            if out.len() >= MAX_COPIES {
                return out;
            }
            out.push(Point::new(
                b.x0 + w / 2.0 + i as f64 * px + shift,
                b.y0 + h / 2.0 + j as f64 * py,
            ));
        }
    }
    out
}

/// Points and turn angles (degrees, along the edge) one `spacing` apart
/// round the edges of `b`, starting at its top left corner, clockwise.
pub fn border_points(b: Rect, spacing: f64) -> Vec<(Point, f64)> {
    let mut out = Vec::new();
    if !ok(&b) || !(spacing.is_finite() && spacing > 0.0) {
        return out;
    }
    let corners = [
        Point::new(b.x0, b.y0),
        Point::new(b.x1, b.y0),
        Point::new(b.x1, b.y1),
        Point::new(b.x0, b.y1),
    ];
    let mut poly: Vec<Point> = corners.to_vec();
    poly.push(corners[0]);
    along(&poly, spacing, true)
}

/// Points one `spacing` apart along the polyline (arc length), with the
/// turn angle at each (degrees). `closed` makes the walk stop short of the
/// last point, so a loop does not double its start.
pub fn along(poly: &[Point], spacing: f64, closed: bool) -> Vec<(Point, f64)> {
    let mut out = Vec::new();
    if poly.len() < 2 || !(spacing.is_finite() && spacing > 0.0) {
        return out;
    }
    let total: f64 = poly.windows(2).map(|w| (w[1] - w[0]).hypot()).sum();
    if !(total > 0.0) {
        return out;
    }
    let count = if closed {
        (total / spacing).floor() as usize
    } else {
        (total / spacing).floor() as usize + 1
    };
    let mut seg = 0usize;
    let mut seg_start = 0.0;
    for k in 0..count.min(MAX_COPIES) {
        let target = k as f64 * spacing;
        while seg + 2 < poly.len() {
            let len = (poly[seg + 1] - poly[seg]).hypot();
            if seg_start + len >= target {
                break;
            }
            seg_start += len;
            seg += 1;
        }
        let a = poly[seg];
        let b = poly[seg + 1];
        let len = (b - a).hypot().max(1e-12);
        let t = ((target - seg_start) / len).clamp(0.0, 1.0);
        let p = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        let angle = (b.y - a.y).atan2(b.x - a.x).to_degrees();
        out.push((p, angle));
    }
    out
}

/// The transform that moves a motif with bounds centre `c` to `at`, and
/// turns it by `angle` degrees about `at` when given.
pub fn place(c: Point, at: Point, angle: Option<f64>) -> Affine {
    match angle {
        None => Affine::translate(Vec2::new(at.x - c.x, at.y - c.y)),
        Some(deg) => {
            Affine::translate(Vec2::new(at.x, at.y))
                * Affine::rotate(deg.to_radians())
                * Affine::translate(Vec2::new(-c.x, -c.y))
        }
    }
}

impl crate::app::App {
    /// Make the pattern from the selection (the motif). Returns the number
    /// of copies added.
    pub fn pattern_maker_apply(&mut self, s: Settings) -> usize {
        let motif = self.selected_shapes();
        let Some(bounds) = self.selection_bounds() else {
            self.status = "Select the motif first".into();
            return 0;
        };
        if motif.is_empty() {
            self.status = "Select the motif first".into();
            return 0;
        }
        let (w, h) = (bounds.width(), bounds.height());
        let c = Point::new(bounds.x0 + w / 2.0, bounds.y0 + h / 2.0);
        // Where each copy goes, and the turn it gets.
        let targets: Vec<(Point, Option<f64>)> = match s.layout {
            Layout::Grid => grid_centres(bounds, w, h, &s)
                .into_iter()
                .map(|p| (p, None))
                .collect(),
            Layout::Border => border_points(bounds, s.spacing)
                .into_iter()
                .map(|(p, a)| (p, s.turn_to_curve.then_some(a)))
                .collect(),
            Layout::AlongCurve => {
                let curve = self.open_curve_points();
                let pts = curve.unwrap_or_else(|| {
                    border_points(bounds, 1.0).into_iter().map(|(p, _)| p).collect()
                });
                along(&pts, s.spacing, false)
                    .into_iter()
                    .map(|(p, a)| (p, s.turn_to_curve.then_some(a)))
                    .collect()
            }
        };
        // The grid's first copy is the motif's own place: skip it.
        let skip_first = matches!(s.layout, Layout::Grid);
        let Some(layer) = self.active_layer() else {
            return 0;
        };
        let mut cmds = Vec::new();
        for (i, (at, angle)) in targets.into_iter().enumerate() {
            if skip_first && i == 0 {
                continue;
            }
            for m in &motif {
                let mut copy: Shape = m.clone();
                copy.id = self.engine.new_shape_id();
                copy.transform = place(c, at, angle) * m.transform;
                cmds.push(Command::AddShape { layer, shape: copy });
            }
        }
        let added = cmds.len() / motif.len().max(1);
        if added == 0 {
            return 0;
        }
        if let Err(e) = self.engine.run_batch("Pattern Maker", &cmds) {
            self.status = format!("Pattern Maker: {e}");
            return 0;
        }
        added
    }

    /// The points of the first selected open curve, flattened, if any.
    fn open_curve_points(&self) -> Option<Vec<Point>> {
        for s in self.selected_shapes() {
            if let ShapeKind::Path { closed: false, .. } = s.kind {
                let mut pts: Vec<Point> = Vec::new();
                tracedraw_core::geometry::flatten(&s.page_path(), 0.2, &mut |el| match el {
                    tracedraw_core::geometry::PathEl::MoveTo(p)
                    | tracedraw_core::geometry::PathEl::LineTo(p) => pts.push(p),
                    _ => {}
                });
                if pts.len() >= 2 {
                    return Some(pts);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2 by 3 grid with a 2 mm gap: 6 centres, the first at the motif's
    /// own place; half drop shifts the second row.
    #[test]
    fn grid_makes_columns_and_rows_with_gaps() {
        let b = Rect::new(0.0, 0.0, 10.0, 10.0);
        let s = Settings {
            columns: 2,
            rows: 3,
            gap: 2.0,
            ..Settings::default()
        };
        let g = grid_centres(b, 10.0, 10.0, &s);
        assert_eq!(g.len(), 6);
        assert_eq!(g[0], Point::new(5.0, 5.0));
        assert_eq!(g[1], Point::new(17.0, 5.0));
        let half = grid_centres(b, 10.0, 10.0, &Settings { half_drop: true, ..s });
        assert_eq!(half[2], Point::new(11.0, 17.0), "every second row shifts");
    }

    /// Border copies go round the box one spacing apart, and the walk
    /// closes without doubling the start.
    #[test]
    fn border_walks_the_box_at_the_spacing() {
        let b = Rect::new(0.0, 0.0, 40.0, 20.0);
        let p = border_points(b, 20.0);
        assert_eq!(p.len(), 6, "perimeter 120 mm / 20");
        assert_eq!(p[0].0, Point::new(0.0, 0.0));
        assert_eq!(p[1].0, Point::new(20.0, 0.0));
        assert!((p[1].1 - 0.0).abs() < 1e-9, "the top edge runs right");
    }

    /// Along a curve the copies follow the line and turn with it.
    #[test]
    fn along_a_curve_turns_with_the_line() {
        let line = [Point::new(0.0, 0.0), Point::new(100.0, 0.0), Point::new(100.0, 100.0)];
        let a = along(&line, 50.0, false);
        assert_eq!(a.len(), 5);
        assert_eq!(a[1].0, Point::new(50.0, 0.0));
        assert!((a[1].1 - 0.0).abs() < 1e-9);
        assert_eq!(a[2].0, Point::new(100.0, 0.0));
        assert!((a[3].1 - 90.0).abs() < 1e-9, "round the corner it runs up");
        assert!(along(&[Point::new(0.0, 0.0)], 5.0, false).is_empty());
    }

    /// A motif moved to a place lands its centre there, and turns about it.
    #[test]
    fn place_moves_the_centre_and_turns_about_it() {
        let t = place(Point::new(5.0, 5.0), Point::new(25.0, 5.0), None);
        let moved = t * tracedraw_core::geometry::Point::new(5.0, 5.0);
        assert!((moved.x - 25.0).abs() < 1e-9 && (moved.y - 5.0).abs() < 1e-9);
        let turned = place(Point::new(5.0, 5.0), Point::new(25.0, 5.0), Some(90.0));
        let c = turned * Point::new(5.0, 5.0);
        assert!((c.x - 25.0).abs() < 1e-6 && (c.y - 5.0).abs() < 1e-6);
    }
}

/// The Pattern Maker window: the layout, its numbers, and Apply.
pub fn pattern_maker_window(app: &mut crate::app::App, ctx: &egui::Context) {
    if !app.show_pattern_maker {
        return;
    }
    let mut open = true;
    let mut apply = false;
    crate::ui::chrome::window(crate::i18n::tr("pattern_maker.title"))
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            let s = &mut app.pattern_settings;
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut s.layout, Layout::Grid, crate::i18n::tr("pattern_maker.grid"));
                ui.selectable_value(&mut s.layout, Layout::Border, crate::i18n::tr("pattern_maker.border"));
                ui.selectable_value(&mut s.layout, Layout::AlongCurve, crate::i18n::tr("pattern_maker.curve"));
            });
            match s.layout {
                Layout::Grid => {
                    ui.add(egui::Slider::new(&mut s.columns, 1..=40).text(crate::i18n::tr("pattern_maker.columns")));
                    ui.add(egui::Slider::new(&mut s.rows, 1..=40).text(crate::i18n::tr("pattern_maker.rows")));
                    ui.add(egui::Slider::new(&mut s.gap, 0.0..=50.0).suffix(" mm").text(crate::i18n::tr("pattern_maker.gap")));
                    ui.checkbox(&mut s.half_drop, crate::i18n::tr("pattern_maker.half_drop"));
                }
                Layout::Border | Layout::AlongCurve => {
                    ui.add(egui::Slider::new(&mut s.spacing, 1.0..=200.0).suffix(" mm").text(crate::i18n::tr("pattern_maker.spacing")));
                    ui.checkbox(&mut s.turn_to_curve, crate::i18n::tr("pattern_maker.turn"));
                }
            }
            ui.label(crate::i18n::tr("pattern_maker.note"));
            apply = ui.button(crate::i18n::tr("pattern_maker.apply")).clicked();
        });
    if apply {
        let s = app.pattern_settings;
        app.pattern_maker_apply(s);
    }
    if !open {
        app.show_pattern_maker = false;
    }
}
