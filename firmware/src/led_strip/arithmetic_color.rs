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
            r: (self.r as f32 * c) as u8,
            g: (self.g as f32 * c) as u8,
            b: (self.b as f32 * c) as u8,
        }
    }
}
