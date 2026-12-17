//! Adds basic arithmetic to [`RGB8`] triplets.

use smart_leds::RGB8;

/// Adds basic arithmetic to color values.
pub trait ArithmeticColor {
    /// Scale the colour by scaling each channel by `c`, saturating at
    /// full white.
    fn scaled(self, c: f32) -> Self;
}

impl ArithmeticColor for RGB8 {
    fn scaled(self, c: f32) -> Self {
        assert!(c >= 0f32, "Color cannot be scaled by negative constant.");
        Self {
            r: (f32::from(self.r) * c) as u8,
            g: (f32::from(self.g) * c) as u8,
            b: (f32::from(self.b) * c) as u8,
        }
    }
}
