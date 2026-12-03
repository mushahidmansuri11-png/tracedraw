//! The CMYK inks of a sampled colour, in per cent, for the Eyedropper's bar
//! (the bar shows them beside the RGB). A colour in another model is
//! converted to CMYK first; a spot or registration colour uses its process
//! inks.

use tracedraw_core::Color;

/// The four inks in per cent (0 to 100).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inks(pub f32, pub f32, pub f32, pub f32);

/// The CMYK inks of `c` in per cent.
pub fn inks(c: Color) -> Inks {
    let k = match c {
        Color::Cmyk { .. } => c,
        other => other.process().convert_to("CMYK"),
    };
    match k {
        Color::Cmyk { c, m, y, k } => Inks(c * 100.0, m * 100.0, y * 100.0, k * 100.0),
        _ => Inks(0.0, 0.0, 0.0, 100.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A CMYK colour keeps its inks; pure black is all key ink.
    #[test]
    fn the_inks_are_in_per_cent() {
        assert_eq!(inks(Color::Cmyk { c: 0.5, m: 0.0, y: 0.25, k: 1.0 }), Inks(50.0, 0.0, 25.0, 100.0));
        let black = inks(Color::rgb8(0, 0, 0));
        assert!((black.3 - 100.0).abs() < 0.5, "{black:?}");
    }
}
