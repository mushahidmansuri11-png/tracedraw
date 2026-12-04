//! The Eraser's shape: the nib (along the drag, as before), or what lies
//! inside a box, an oval or a lasso drawn by the drag. The shape modes take
//! the drag's first and last points as the box's corners (box and oval) or
//! its whole path as the lasso, and the Eraser takes that area out of the
//! selected objects, one undo step as before.

use tracedraw_core::geometry::{BezPath, Ellipse, Point, Rect, Shape};

/// Which shape the Eraser removes with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EraserShape {
    /// The nib: the drag's own width, along the line.
    #[default]
    Nib,
    /// The rectangle with the drag's first and last points as corners.
    Box,
    /// The ellipse inside the box of the drag's first and last points.
    Oval,
    /// The closed shape the drag draws.
    Lasso,
}

/// The area a shape mode removes, from the drag's `points`. None for the nib
/// (which keeps its own band) and for a drag too small to make an area.
pub fn band(shape: EraserShape, points: &[Point]) -> Option<BezPath> {
    match shape {
        EraserShape::Nib => None,
        EraserShape::Box => corners(points).map(|r| r.to_path(0.01)),
        EraserShape::Oval => corners(points).map(|r| {
            let c = r.center();
            Ellipse::new(c, (r.width() / 2.0, r.height() / 2.0), 0.0).to_path(0.01)
        }),
        EraserShape::Lasso => {
            if points.len() < 3 {
                return None;
            }
            let mut out = BezPath::new();
            out.move_to(points[0]);
            for p in &points[1..] {
                out.line_to(*p);
            }
            out.close_path();
            Some(out)
        }
    }
}

/// The box with the first and last points as opposite corners, if it has
/// an area.
fn corners(points: &[Point]) -> Option<Rect> {
    let (a, b) = (points.first()?, points.last()?);
    if points.len() < 2 || (a.x - b.x).abs() < 1e-9 || (a.y - b.y).abs() < 1e-9 {
        return None;
    }
    Some(Rect::new(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 20 by 10 box is 200 square mm, its oval about 157, a lasso that is
    /// a triangle of the same corners 100; a line of a drag makes no area.
    #[test]
    fn the_shapes_cover_their_areas() {
        let pts = [Point::new(0.0, 0.0), Point::new(20.0, 10.0)];
        assert!((band(EraserShape::Box, &pts).unwrap().area().abs() - 200.0).abs() < 1e-6);
        assert!((band(EraserShape::Oval, &pts).unwrap().area().abs() - 157.08).abs() < 0.5);
        let tri = [Point::new(0.0, 0.0), Point::new(20.0, 0.0), Point::new(0.0, 10.0)];
        assert!((band(EraserShape::Lasso, &tri).unwrap().area().abs() - 100.0).abs() < 1e-6);
        assert!(band(EraserShape::Box, &pts[..1]).is_none());
        assert!(band(EraserShape::Box, &[Point::new(0.0, 0.0), Point::new(20.0, 0.0)]).is_none());
        assert!(band(EraserShape::Nib, &pts).is_none());
    }
}
