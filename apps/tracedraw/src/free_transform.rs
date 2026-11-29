//! Free Transform box, as Illustrator's has it: with the Free Transform
//! tool and objects selected, their bounding box shows eight handles and a
//! rotate knob above the top edge. A corner handle scales both ways, an
//! edge handle one way; Shift keeps the proportions, Alt scales from the
//! centre. The knob turns the selection about the box's centre. The move is
//! applied when the drag is let go, as one undo step ("Transform"), and
//! Escape or a drag that changes nothing leaves the objects as they were.
//! See docs/behavior/transformations.md.

use crate::app::App;
use crate::i18n::tr;
use egui::{Color32, Pos2, Rect as ScreenRect, Sense, Stroke, Vec2};
use tracedraw_core::geometry::{Affine, Point, Rect};
use tracedraw_core::ShapeKind;

/// Which handle the drag took.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
    Rotate,
}

/// The drag in progress: its handle, the box it started from and where it
/// started.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag {
    pub grip: Grip,
    pub start: Rect,
    pub from: Point,
    /// Ctrl on a corner: the corner moves alone and the box becomes a
    /// free distort (see `distort_corners`).
    pub distort: bool,
}

const HANDLE: f32 = 14.0;
const REACH: f32 = 22.0;
const KNOB_GAP: f32 = 26.0;

/// The move a handle makes when the pointer goes from `from` to `to`, about
/// the box `b`: scale about the opposite side (or the centre with `centre`),
/// keeping the proportions with `keep`; the rotate knob turns about the
/// centre. With `skew` (Ctrl) an edge handle shears the box instead: the
/// top and bottom edges slide along x, the left and right ones along y.
/// Degenerate boxes and pointers give the identity.
pub fn move_for(grip: Grip, b: Rect, from: Point, to: Point, keep: bool, centre: bool, skew: bool) -> Affine {
    let c = Point::new(b.x0 + b.width() / 2.0, b.y0 + b.height() / 2.0);
    if grip == Grip::Rotate {
        let a0 = (from.y - c.y).atan2(from.x - c.x);
        let a1 = (to.y - c.y).atan2(to.x - c.x);
        return Affine::translate(c.to_vec2()) * Affine::rotate(a1 - a0) * Affine::translate(-c.to_vec2());
    }
    if skew && matches!(grip, Grip::N | Grip::S | Grip::E | Grip::W) {
        // The far edge stays put; the handle's edge slides by the drag.
        let far = match grip {
            Grip::N => Point::new(c.x, b.y1),
            Grip::S => Point::new(c.x, b.y0),
            Grip::E => Point::new(b.x0, c.y),
            _ => Point::new(b.x1, c.y),
        };
        let shear = if matches!(grip, Grip::N | Grip::S) {
            let d = from.y - far.y;
            let k = if d.abs() < 1e-6 { 0.0 } else { (to.x - from.x) / d };
            Affine::new([1.0, 0.0, k, 1.0, 0.0, 0.0])
        } else {
            let d = from.x - far.x;
            let m = if d.abs() < 1e-6 { 0.0 } else { (to.y - from.y) / d };
            Affine::new([1.0, m, 0.0, 1.0, 0.0, 0.0])
        };
        return Affine::translate(far.to_vec2()) * shear * Affine::translate(-far.to_vec2());
    }
    let anchor = if centre {
        c
    } else {
        Point::new(
            match grip {
                Grip::W | Grip::NW | Grip::SW => b.x1,
                Grip::E | Grip::NE | Grip::SE => b.x0,
                _ => c.x,
            },
            match grip {
                Grip::N | Grip::NW | Grip::NE => b.y1,
                Grip::S | Grip::SW | Grip::SE => b.y0,
                _ => c.y,
            },
        )
    };
    let ratio = |a: f64, f: f64, t: f64| {
        let d = f - a;
        if d.abs() < 1e-6 {
            1.0
        } else {
            (t - a) / d
        }
    };
    let horiz = matches!(grip, Grip::E | Grip::W | Grip::NE | Grip::NW | Grip::SE | Grip::SW);
    let vert = matches!(grip, Grip::N | Grip::S | Grip::NE | Grip::NW | Grip::SE | Grip::SW);
    let mut sx = if horiz { ratio(anchor.x, from.x, to.x) } else { 1.0 };
    let mut sy = if vert { ratio(anchor.y, from.y, to.y) } else { 1.0 };
    if keep && horiz && vert {
        let s = if sx.abs() > sy.abs() { sx } else { sy };
        sx = s;
        sy = s;
    }
    Affine::translate(anchor.to_vec2()) * Affine::scale_non_uniform(sx, sy) * Affine::translate(-anchor.to_vec2())
}

/// The eight handle positions and the knob, in screen space, of the box.
fn handles(r: ScreenRect) -> [(Grip, Pos2); 9] {
    let (cx, cy) = (r.center().x, r.center().y);
    [
        (Grip::NW, r.left_top()),
        (Grip::N, Pos2::new(cx, r.top())),
        (Grip::NE, r.right_top()),
        (Grip::E, Pos2::new(r.right(), cy)),
        (Grip::SE, r.right_bottom()),
        (Grip::S, Pos2::new(cx, r.bottom())),
        (Grip::SW, r.left_bottom()),
        (Grip::W, Pos2::new(r.left(), cy)),
        (Grip::Rotate, Pos2::new(cx, r.top() - KNOB_GAP)),
    ]
}

/// The handle a press at `p` takes, nearest first, within reach.
pub fn grip_at(r: ScreenRect, p: Pos2) -> Option<Grip> {
    handles(r)
        .into_iter()
        .filter(|(_, h)| h.distance(p) <= REACH)
        .min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p)))
        .map(|(g, _)| g)
}

/// The box, its handles, the gestures and the Escape key.
pub fn on_drawing(app: &mut App, ui: &mut egui::Ui, canvas: ScreenRect) {
    if app.tool != crate::tools::Tool::FreeTransform || app.selection.is_empty() {
        app.free_transform_drag = None;
        return;
    }
    let Some(bounds) = app.selection_bounds() else {
        return;
    };
    let ctx = ui.ctx().clone();
    let view = app.view;
    let to_screen = |r: Rect| {
        ScreenRect::from_two_pos(
            view.to_screen(Point::new(r.x0, r.y0)),
            view.to_screen(Point::new(r.x1, r.y1)),
        )
    };
    let mut apply: Option<Affine> = None;
    let mut distort_preview: Option<[Point; 4]> = None;
    let mut distort_release: Option<[Point; 4]> = None;
    let cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    egui::Area::new(egui::Id::new("free_transform_box"))
        .order(egui::Order::Middle)
        .fixed_pos(canvas.min)
        .show(&ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(canvas.size(), Sense::click_and_drag());
            let painter = ui.painter_at(rect);
            let accent = crate::theme::Tokens::ACCENT;
            let drag = app.free_transform_drag;
            // The box the drag shows: the start box moved by the move so far.
            let shown = match (drag, resp.interact_pointer_pos()) {
                (Some(d), Some(pos)) => {
                    let (keep, centre, skew) = ctx.input(|i| {
                        (i.modifiers.shift, i.modifiers.alt, i.modifiers.ctrl)
                    });
                    if d.distort {
                        let dst = distort_corners(d.start, d.grip, view.to_page(pos));
                        if let Some(q) = dst {
                            distort_preview = Some(q);
                        }
                        d.start
                    } else {
                        let t = move_for(d.grip, d.start, d.from, view.to_page(pos), keep, centre, skew);
                        let r = t.transform_rect_bbox(d.start);
                        apply = Some(t);
                        r
                    }
                }
                _ => bounds,
            };
            let sr = to_screen(shown);
            painter.rect_stroke(sr, 0.0, Stroke::new(1.0, accent), egui::StrokeKind::Middle);
            for (g, h) in handles(sr) {
                if g == Grip::Rotate {
                    painter.line_segment([Pos2::new(h.x, sr.top()), h], Stroke::new(1.0, accent));
                    painter.circle(h, HANDLE / 2.0, Color32::WHITE, Stroke::new(2.0, accent));
                } else {
                    let q = ScreenRect::from_center_size(h, Vec2::splat(HANDLE));
                    painter.rect_filled(q, 2.0, Color32::WHITE);
                    painter.rect_stroke(q, 2.0, Stroke::new(1.5, accent), egui::StrokeKind::Middle);
                }
            }
            if resp.drag_started() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if let Some(g) = grip_at(sr, pos) {
                        let ctrl = ctx.input(|i| i.modifiers.ctrl);
                        app.free_transform_drag = Some(Drag {
                            grip: g,
                            start: bounds,
                            from: view.to_page(pos),
                            distort: ctrl && matches!(g, Grip::NW | Grip::NE | Grip::SE | Grip::SW),
                        });
                    }
                }
            }
            if resp.drag_stopped() {
                if let Some(d) = app.free_transform_drag.take() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let (keep, centre, skew) = ctx.input(|i| {
                            (i.modifiers.shift, i.modifiers.alt, i.modifiers.ctrl)
                        });
                        if d.distort {
                            distort_release = distort_corners(d.start, d.grip, view.to_page(pos));
                        } else {
                            let t = move_for(d.grip, d.start, d.from, view.to_page(pos), keep, centre, skew);
                            if t != Affine::IDENTITY {
                                apply = Some(t);
                            }
                        }
                    }
                }
            }
        });
    if cancel {
        app.free_transform_drag = None;
        return;
    }
    if let Some(q) = distort_preview {
        // The distorted outline, as the drag shows it.
        let pts: Vec<Pos2> = q.iter().map(|p| view.to_screen(*p)).collect();
        ui.painter().add(egui::Shape::closed_line(pts, Stroke::new(1.5, crate::theme::Tokens::ACCENT)));
    }
    if let Some(q) = distort_release {
        app.distort_selection(bounds, q);
        app.status = tr("status.free_transform");
    }
    if let Some(t) = apply {
        // Only the release applies; the drag itself only shows the box.
        if app.free_transform_drag.is_none() && t != Affine::IDENTITY {
            app.transform_selection(t);
            app.status = tr("status.free_transform");
        }
    }
}

/// The corners of the box `b` in the order top-left, top-right,
/// bottom-right, bottom-left.
pub fn corners_of(b: Rect) -> [Point; 4] {
    [
        Point::new(b.x0, b.y0),
        Point::new(b.x1, b.y0),
        Point::new(b.x1, b.y1),
        Point::new(b.x0, b.y1),
    ]
}

/// The four corners after a free distort: the corner `grip` names moves to
/// `to`, the other three stay. None for a grip that is not a corner.
pub fn distort_corners(b: Rect, grip: Grip, to: Point) -> Option<[Point; 4]> {
    let i = match grip {
        Grip::NW => 0,
        Grip::NE => 1,
        Grip::SE => 2,
        Grip::SW => 3,
        _ => return None,
    };
    let mut c = corners_of(b);
    c[i] = to;
    Some(c)
}

/// The projective map that takes the four corners `src` to `dst`: eight
/// numbers, by Gauss-Jordan. None when the corners are degenerate.
pub fn homography(src: [Point; 4], dst: [Point; 4]) -> Option<[f64; 8]> {
    let mut m = [[0.0f64; 9]; 8];
    for i in 0..4 {
        let (u, v) = (src[i].x, src[i].y);
        let (x, y) = (dst[i].x, dst[i].y);
        m[2 * i] = [u, v, 1.0, 0.0, 0.0, 0.0, -x * u, -x * v, x];
        m[2 * i + 1] = [0.0, 0.0, 0.0, u, v, 1.0, -y * u, -y * v, y];
    }
    for c in 0..8 {
        let mut best = c;
        for r in c + 1..8 {
            if m[r][c].abs() > m[best][c].abs() {
                best = r;
            }
        }
        if m[best][c].abs() < 1e-12 {
            return None;
        }
        m.swap(c, best);
        let p = m[c][c];
        for k in c..9 {
            m[c][k] /= p;
        }
        for r in 0..8 {
            if r != c {
                let f = m[r][c];
                if f != 0.0 {
                    for k in c..9 {
                        m[r][k] -= f * m[c][k];
                    }
                }
            }
        }
    }
    let mut out = [0.0; 8];
    for (i, o) in out.iter_mut().enumerate() {
        *o = m[i][8];
    }
    Some(out)
}

/// The point `p` taken through the projective map `h`.
pub fn project(h: &[f64; 8], p: Point) -> Point {
    let den = h[6] * p.x + h[7] * p.y + 1.0;
    if den.abs() < 1e-12 {
        return p;
    }
    Point::new(
        (h[0] * p.x + h[1] * p.y + h[2]) / den,
        (h[3] * p.x + h[4] * p.y + h[5]) / den,
    )
}

/// The path with every point taken through `f`, curves included (their
/// control points are mapped too, which keeps a straight line straight and
/// bends curves as the box bends).
pub fn map_path(path: &tracedraw_core::geometry::BezPath, f: &dyn Fn(Point) -> Point) -> tracedraw_core::geometry::BezPath {
    use tracedraw_core::geometry::PathEl;
    let els: Vec<PathEl> = path
        .elements()
        .iter()
        .map(|el| match *el {
            PathEl::MoveTo(p) => PathEl::MoveTo(f(p)),
            PathEl::LineTo(p) => PathEl::LineTo(f(p)),
            PathEl::QuadTo(a, b) => PathEl::QuadTo(f(a), f(b)),
            PathEl::CurveTo(a, b, c) => PathEl::CurveTo(f(a), f(b), f(c)),
            PathEl::ClosePath => PathEl::ClosePath,
        })
        .collect();
    tracedraw_core::geometry::BezPath::from_vec(els)
}

impl App {
    /// Free Distort on the selection: the box `src` (its corners in page
    /// coordinates) becomes the quadrilateral `dst`, every chosen object's
    /// outline taken through the projective map. One undo step "Distort".
    /// Text, groups and pictures are left as they are.
    pub fn distort_selection(&mut self, src: Rect, dst: [Point; 4]) -> bool {
        let Some(h) = homography(corners_of(src), dst) else {
            return false;
        };
        let f = |p: Point| project(&h, p);
        let mut cmds = Vec::new();
        for s in self.selected_shapes() {
            let closed = match &s.kind {
                ShapeKind::Path { closed, .. } => *closed,
                ShapeKind::Rect { .. } | ShapeKind::Ellipse { .. } | ShapeKind::Polygon { .. } => true,
                _ => continue,
            };
            let mapped = map_path(&s.page_path(), &f);
            let local = s.transform.inverse() * mapped;
            cmds.push(tracedraw_core::Command::SetShapeKind {
                shape: s.id,
                kind: ShapeKind::Path { path: local, closed },
            });
        }
        if cmds.is_empty() {
            return false;
        }
        if let Err(e) = self.engine.run_batch("Distort", &cmds) {
            self.status = e.to_string();
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b() -> Rect {
        Rect::new(0.0, 0.0, 10.0, 10.0)
    }

    /// Dragging the east handle to x = 20 doubles the width from the west
    /// side; the north-west corner does not move.
    #[test]
    fn an_edge_handle_scales_from_the_opposite_side() {
        let t = move_for(Grip::E, b(), Point::new(10.0, 5.0), Point::new(20.0, 5.0), false, false, false);
        let r = t.transform_rect_bbox(b());
        assert!((r.x1 - 20.0).abs() < 1e-9 && r.x0.abs() < 1e-9);
        assert!((r.y1 - 10.0).abs() < 1e-9, "the height stays");
    }

    /// A corner with Shift keeps the proportions; from the centre (Alt) the
    /// box grows about its middle.
    #[test]
    fn a_corner_keeps_proportions_and_alt_scales_from_the_centre() {
        let t = move_for(Grip::SE, b(), Point::new(10.0, 10.0), Point::new(20.0, 15.0), true, false, false);
        let r = t.transform_rect_bbox(b());
        assert!((r.width() - r.height()).abs() < 1e-9);
        let c = move_for(Grip::E, b(), Point::new(10.0, 5.0), Point::new(15.0, 5.0), false, true, false);
        let m = c.transform_rect_bbox(b());
        assert!((m.x0 + m.x1 - 10.0).abs() < 1e-9, "centred");
    }

    /// The knob turns about the centre by the angle the pointer turned.
    #[test]
    fn the_knob_turns_about_the_centre() {
        let t = move_for(Grip::Rotate, b(), Point::new(5.0, 0.0), Point::new(10.0, 5.0), false, false, false);
        let p = t * Point::new(5.0, 0.0);
        assert!((p.x - 10.0).abs() < 1e-6 && (p.y - 5.0).abs() < 1e-6);
    }

    /// The projective map takes the box's corners to the chosen ones, and a
    /// corner that moves alone leaves the other three in place.
    #[test]
    fn the_distort_maps_the_corners_to_the_new_ones() {
        let src = corners_of(b());
        let dst = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(14.0, 10.0),
            Point::new(0.0, 10.0),
        ];
        let h = homography(src, dst).expect("a homography");
        for i in 0..4 {
            let p = project(&h, src[i]);
            assert!((p.x - dst[i].x).abs() < 1e-6 && (p.y - dst[i].y).abs() < 1e-6, "corner {i}");
        }
        let moved = distort_corners(b(), Grip::SE, Point::new(14.0, 10.0)).expect("corner");
        assert_eq!(moved[0], Point::new(0.0, 0.0));
        assert_eq!(moved[2], Point::new(14.0, 10.0));
        assert!(distort_corners(b(), Grip::E, Point::new(1.0, 1.0)).is_none());
    }

    /// A path taken through the map keeps its straight lines straight.
    #[test]
    fn a_distorted_line_stays_a_line() {
        let mut path = tracedraw_core::geometry::BezPath::new();
        path.move_to(Point::new(0.0, 5.0));
        path.line_to(Point::new(10.0, 5.0));
        let h = homography(corners_of(b()), [
            Point::new(0.0, 0.0),
            Point::new(20.0, 0.0),
            Point::new(20.0, 10.0),
            Point::new(0.0, 10.0),
        ])
        .expect("h");
        let out = map_path(&path, &|p| project(&h, p));
        let pts: Vec<Point> = out
            .elements()
            .iter()
            .filter_map(|e| match e {
                tracedraw_core::geometry::PathEl::MoveTo(p) | tracedraw_core::geometry::PathEl::LineTo(p) => Some(*p),
                _ => None,
            })
            .collect();
        assert_eq!(pts.len(), 2);
        assert!((pts[0].x - 0.0).abs() < 1e-6 && (pts[1].x - 20.0).abs() < 1e-6);
        assert!((pts[0].y - 5.0).abs() < 1e-6 && (pts[1].y - 5.0).abs() < 1e-6);
    }
}
