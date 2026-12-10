use core::{
    iter::Rev,
    slice::{Iter, IterMut},
};

use smart_leds::{RGB8, brightness, colors, gamma};

use crate::led_strip::arithmetic_color::ArithmeticColor;

const FULL_CHANNEL_CURRENT: Amps = Amps(0.02);

#[derive(Debug, defmt::Format, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Amps(pub f32);

// Both inside and outside strips
pub struct LedStrip<const N: usize> {
    leds: [RGB8; N],
}

impl<const N: usize> LedStrip<N> {
    const _ASSERT_EVEN: () = core::assert!(N % 2 == 0, "N must be an even number");

    pub fn new() -> Self {
        Self {
            leds: [colors::BLACK; N],
        }
    }

    #[allow(dead_code)]
    pub fn clear_inside(&mut self) {
        self.leds[..N / 2].fill(colors::BLACK);
    }

    #[allow(dead_code)]
    pub fn clear_outside(&mut self) {
        self.leds[N / 2..].fill(colors::BLACK);
    }

    #[allow(dead_code)]
    pub fn fill(&mut self, color: impl Into<RGB8>) {
        self.leds.fill(color.into());
    }

    #[allow(dead_code)]
    pub fn inside_iter(&mut self) -> Iter<'_, RGB8> {
        self.leds[..N / 2].iter()
    }

    #[allow(dead_code)]
    pub fn outside_iter(&mut self) -> Rev<Iter<'_, RGB8>> {
        self.leds[N / 2..].iter().rev()
    }

    #[allow(dead_code)]
    pub fn inside_iter_mut(&mut self) -> IterMut<'_, RGB8> {
        self.leds[..N / 2].iter_mut()
    }

    #[allow(dead_code)]
    pub fn outside_iter_mut(&mut self) -> Rev<IterMut<'_, RGB8>> {
        self.leds[N / 2..].iter_mut().rev()
    }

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

    #[allow(dead_code)]
    pub fn iter(&self) -> Iter<'_, RGB8> {
        self.leds.iter()
    }

    #[allow(dead_code)]
    pub fn iter_mut(&mut self) -> IterMut<'_, RGB8> {
        self.leds.iter_mut()
    }

    #[allow(dead_code)]
    pub fn leds(&self, max_brightness: u8) -> (Amps, impl Iterator<Item = RGB8>) {
        let make_leds = || brightness(gamma(self.iter().copied()), max_brightness);
        let current_draw = make_leds().fold(0f32, |acc, led| {
            acc + led.r as f32 + led.g as f32 + led.b as f32
        }) * FULL_CHANNEL_CURRENT.0
            / 255.0;
        (Amps(current_draw), make_leds())
    }

    #[allow(dead_code)]
    pub fn wheel(&mut self, offset: f32, scale: f32) {
        self.symmetric_map(|i| wheel(((scale * i as f32 + offset) % 256.0) as u8).scaled(0.6));
    }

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

pub fn wheel(mut wheel_pos: u8) -> RGB8 {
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
