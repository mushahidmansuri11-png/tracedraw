//! Smart objects in the picture editor: a layer whose pixels are kept as a
//! source, with a transform laid over it (scale, turn and shift). Its
//! pixels are drawn from the source each time the transform changes, so
//! scaling or turning it again and again loses no quality. No tool paints
//! on a smart object until it is rasterized (it counts as locked, see
//! `PixelImage::active_locked`). See docs/behavior/edit-inside-picture.md.

use crate::pixel_edit::PixelImage;
use image::{Rgba, RgbaImage};

/// The source of a smart object and the transform laid over it.
#[derive(Debug, Clone, PartialEq)]
pub struct SmartSource {
    pub src: RgbaImage,
    /// 1 is the size it was.
    pub scale: f32,
    /// Degrees, clockwise.
    pub angle: f32,
    /// Shift from the centre, picture pixels.
    pub dx: f32,
    pub dy: f32,
}

/// Nearest-pixel sample of `src` at (x, y); outside is clear.
fn sample(src: &RgbaImage, x: f32, y: f32) -> Rgba<u8> {
    let (w, h) = src.dimensions();
    if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 {
        return Rgba([0, 0, 0, 0]);
    }
    *src.get_pixel(x as u32, y as u32)
}

/// `src` scaled by `scale` and turned `angle` degrees about the picture's
/// centre, then moved by (dx, dy), on a clear picture of the same size.
pub fn render(src: &RgbaImage, scale: f32, angle: f32, dx: f32, dy: f32) -> RgbaImage {
    let (w, h) = src.dimensions();
    let mut out = RgbaImage::new(w, h);
    if w == 0 || h == 0 {
        return out;
    }
    let scale = if scale.is_finite() { scale.clamp(0.01, 100.0) } else { 1.0 };
    let (s, c) = angle.to_radians().sin_cos();
    let (cx, cy) = (w as f32 / 2.0 + dx, h as f32 / 2.0 + dy);
    for (x, y, q) in out.enumerate_pixels_mut() {
        let (px, py) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
        let sx = (px * c + py * s) / scale + w as f32 / 2.0;
        let sy = (-px * s + py * c) / scale + h as f32 / 2.0;
        *q = sample(src, sx, sy);
    }
    out
}

impl PixelImage {
    /// The layer in use made a smart object, its pixels kept as the source.
    /// False when it is one already, or there is no layer.
    pub fn make_smart(&mut self) -> bool {
        let src = self.img.clone();
        let Some(l) = self.layers.get_mut(self.active) else {
            return false;
        };
        if l.smart.is_some() {
            return false;
        }
        l.smart = Some(SmartSource {
            src,
            scale: 1.0,
            angle: 0.0,
            dx: 0.0,
            dy: 0.0,
        });
        true
    }

    /// The smart object's transform set, and its pixels drawn again from the
    /// source. False when the layer in use is not a smart object.
    pub fn set_smart(&mut self, scale: f32, angle: f32, dx: f32, dy: f32) -> bool {
        let Some(s) = self.layers.get_mut(self.active).and_then(|l| l.smart.as_mut()) else {
            return false;
        };
        s.scale = scale;
        s.angle = angle;
        s.dx = dx;
        s.dy = dy;
        self.img = render(&s.src, scale, angle, dx, dy);
        true
    }

    /// The smart object's pixels made plain: the transform stays in them and
    /// the source is let go.
    pub fn rasterize_smart(&mut self) -> bool {
        self.layers
            .get_mut(self.active)
            .and_then(|l| l.smart.take())
            .is_some()
    }

    /// The smart object scaled by `factor` (1.25 bigger, 0.8 smaller), kept
    /// within 1 to 400 per cent.
    pub fn scale_smart(&mut self, factor: f32) -> bool {
        let Some(s) = self.layers.get(self.active).and_then(|l| l.smart.as_ref()) else {
            return false;
        };
        let (sc, a, dx, dy) = (s.scale * factor, s.angle, s.dx, s.dy);
        self.set_smart(sc.clamp(0.01, 4.0), a, dx, dy)
    }

    /// The smart object turned by `degrees`, clockwise.
    pub fn turn_smart(&mut self, degrees: f32) -> bool {
        let Some(s) = self.layers.get(self.active).and_then(|l| l.smart.as_ref()) else {
            return false;
        };
        let (sc, a, dx, dy) = (s.scale, s.angle + degrees, s.dx, s.dy);
        self.set_smart(sc, a, dx, dy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar_picture() -> RgbaImage {
        let mut img = RgbaImage::from_pixel(60, 60, Rgba([0, 0, 0, 0]));
        for y in 28..32 {
            for x in 10..50 {
                img.put_pixel(x, y, Rgba([0, 0, 255, 255]));
            }
        }
        img
    }

    /// Scaling and turning redraw from the source, so no pixels are lost when
    /// the transform is put back; a turn of 90 degrees makes a bar tall.
    #[test]
    fn a_smart_object_redraws_from_its_source() {
        let mut pi = PixelImage::new(bar_picture());
        assert!(!pi.active_locked());
        assert!(pi.make_smart());
        assert!(!pi.make_smart(), "one source only");
        assert!(pi.active_locked(), "no tool paints on a smart object");
        assert!(pi.turn_smart(90.0));
        assert_eq!(pi.img.get_pixel(30, 12)[3], 255, "the bar stands up");
        assert_eq!(pi.img.get_pixel(12, 30)[3], 0);
        assert!(pi.turn_smart(-90.0));
        assert_eq!(pi.img.get_pixel(30, 30)[3], 255, "back as it was");
        assert!(pi.scale_smart(2.0));
        assert_eq!(pi.img.get_pixel(12, 30)[3], 255, "twice as wide");
        assert!(pi.scale_smart(0.5));
        assert_eq!(pi.img.get_pixel(12, 30)[3], 0, "half of it again");
        assert!(pi.rasterize_smart());
        assert!(!pi.active_locked());
        assert!(!pi.set_smart(1.0, 0.0, 0.0, 0.0), "no source now");
    }

    /// The render keeps the picture's size and a zero transform is the
    /// picture.
    #[test]
    fn render_keeps_the_size_and_zero_is_the_same() {
        let img = bar_picture();
        let same = render(&img, 1.0, 0.0, 0.0, 0.0);
        assert_eq!(same, img);
        assert_eq!(render(&img, 2.0, 45.0, 3.0, -2.0).dimensions(), img.dimensions());
    }
}
