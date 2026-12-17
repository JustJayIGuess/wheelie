//! An abstraction of the LED strip to make animating the LED strip more intuitive.

use core::{
    iter::Rev,
    slice::{Iter, IterMut},
};

use smart_leds::{RGB8, brightness, colors, gamma};

const FULL_CHANNEL_CURRENT: Amps = Amps(0.02);

/// A value in Amperes.
#[derive(Debug, defmt::Format, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Amps(pub f32);

/// An LED strip, including both the inside and outside strips.
pub struct LedStrip<const N: usize> {
    leds: [RGB8; N],
}

impl<const N: usize> Default for LedStrip<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> LedStrip<N> {
    const _ASSERT_EVEN: () = core::assert!(N.is_multiple_of(2), "N must be an even number");

    /// Create a new LED strip
    pub fn new() -> Self {
        Self {
            leds: [colors::BLACK; N],
        }
    }

    /// Turn off all LEDs on the inside strip.
    #[allow(dead_code)]
    pub fn clear_inside(&mut self) {
        self.leds[..N / 2].fill(colors::BLACK);
    }

    /// Turn off all LEDs on the outside strip.
    #[allow(dead_code)]
    pub fn clear_outside(&mut self) {
        self.leds[N / 2..].fill(colors::BLACK);
    }

    /// Fill the entire strip (inside and outside) with `color`.
    #[allow(dead_code)]
    pub fn fill(&mut self, color: impl Into<RGB8>) {
        self.leds.fill(color.into());
    }

    /// Iterate over the LEDs on the inside of the skate.
    #[allow(dead_code)]
    pub fn inside_iter(&mut self) -> Iter<'_, RGB8> {
        self.leds[..N / 2].iter()
    }

    /// Iterate over the LEDs on the outside of the skate.
    #[allow(dead_code)]
    pub fn outside_iter(&mut self) -> Rev<Iter<'_, RGB8>> {
        self.leds[N / 2..].iter().rev()
    }

    /// Iterate mutably over the LEDs on the inside of the skate.
    #[allow(dead_code)]
    pub fn inside_iter_mut(&mut self) -> IterMut<'_, RGB8> {
        self.leds[..N / 2].iter_mut()
    }

    /// Iterate mutably over the LEDs on the outside of the skate.
    #[allow(dead_code)]
    pub fn outside_iter_mut(&mut self) -> Rev<IterMut<'_, RGB8>> {
        self.leds[N / 2..].iter_mut().rev()
    }

    /// Map a colour to each adjacent LED on the inside and outside strips
    /// according to their positions from the back of the skate.
    #[allow(dead_code)]
    pub fn symmetric_map<F>(&mut self, mut f: F)
    where
        F: FnMut(usize) -> RGB8,
    {
        for (i, led) in self.inside_iter_mut().enumerate() {
            *led = f(i);
        }
        for (i, led) in self.outside_iter_mut().enumerate() {
            *led = f(i);
        }
    }

    /// Iterate over all LEDs
    #[allow(dead_code)]
    pub fn iter(&self) -> Iter<'_, RGB8> {
        self.leds.iter()
    }

    /// Iterate mutably over all LEDs.
    #[allow(dead_code)]
    pub fn iter_mut(&mut self) -> IterMut<'_, RGB8> {
        self.leds.iter_mut()
    }

    /// Render this LED strip into data to be written to the [`ws2812_driver`][`crate::led_strip::ws2812_driver`].
    #[allow(dead_code)]
    pub fn leds(&self, max_brightness: u8) -> (Amps, impl Iterator<Item = RGB8>) {
        let make_leds = || brightness(gamma(self.iter().copied()), max_brightness);
        let current_draw = make_leds().fold(0f32, |acc, led| {
            acc + f32::from(led.r) + f32::from(led.g) + f32::from(led.b)
        }) * FULL_CHANNEL_CURRENT.0
            / 255.0;
        (Amps(current_draw), make_leds())
    }

    /// Fill the LED strip with a symmetric rainbow pattern.
    #[allow(dead_code)]
    pub fn wheel(&mut self, offset: f32, scale: f32) {
        self.symmetric_map(|i| wheel(((scale * i as f32 + offset) % 256.0) as u8));
    }

    /// Fill the LED strip with a coloured slider.
    #[allow(dead_code)]
    pub fn slider(&mut self, percent: f32, foreground: RGB8, background: RGB8) {
        let num_leds = (percent * N as f32 / 2.0) as usize;
        self.symmetric_map(|i| {
            if i <= num_leds {
                foreground
            } else {
                background
            }
        });
    }
}

fn wheel(mut wheel_pos: u8) -> RGB8 {
    wheel_pos = 255 - wheel_pos;
    if wheel_pos < 85 {
        return (255 - wheel_pos * 3, 0, wheel_pos * 3).into();
    }
    if wheel_pos < 170 {
        wheel_pos -= 85;
        return (0, wheel_pos * 3, 255 - wheel_pos * 3).into();
    }
    wheel_pos -= 170;
    (wheel_pos * 3, 255 - wheel_pos * 3, 0).into()
}
