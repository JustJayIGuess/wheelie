//! A driver for the physical WS2812 LED strip.

use embassy_stm32::time::Hertz;
use embedded_hal::spi::ErrorType;
use embedded_hal_async::spi::SpiBus;
use smart_leds::{RGB8, SmartLedsWriteAsync};

/// 4 spi bits at 3.2MHz -> 1 ws2812b data bit at 800 kHz
pub const DRIVER_FREQ: Hertz = Hertz(3_200_000);
const PATTERNS: [u8; 4] = [0b1000_1000, 0b1000_1110, 0b1110_1000, 0b1110_1110];

/// The WS2812 driver, using an SPI tx-only bus.
/// 
/// # Important Note:
/// `N = NUM_LEDS + 1`, as the array stored internally must have an extra space
/// to put zeroes so the SPI peripheral can warm up before writing LED data.
pub struct Ws2812<SPI: SpiBus<u8>, const N: usize> {
    spi: SPI,
    encoded: [[u8; 12]; N],
}

impl<SPI: SpiBus<u8>, const N: usize> Ws2812<SPI, N> {
    /// Create a new WS2812 driver, with the given SPI bus
    pub fn new(spi: SPI) -> Self {
        Self {
            spi,
            encoded: [Default::default(); N],
        }
    }
}

impl<SPI, E, const N: usize> SmartLedsWriteAsync for Ws2812<SPI, N>
where
    SPI: SpiBus<u8, Error = E>,
{
    type Error = E;
    type Color = RGB8;

    async fn write<T, I>(&mut self, iter: T) -> Result<(), <SPI as ErrorType>::Error>
    where
        T: IntoIterator<Item = I>,
        I: Into<Self::Color>,
    {
        for (encoded, rgb8) in self.encoded.iter_mut().skip(1).zip(iter) {
            let rgb_color = rgb8.into();
            let color = [rgb_color.g, rgb_color.r, rgb_color.b];
            for (i, mut channel) in color.into_iter().enumerate() {
                for j in 0..4 {
                    let pattern_idx = ((channel & 0b1100_0000) >> 6) as usize;
                    encoded[i * 4 + j] = PATTERNS[pattern_idx];
                    channel <<= 2;
                }
            }
        }

        let blank = [0u8; 100];
        self.spi.write(self.encoded.as_flattened()).await?;
        self.spi.write(&blank).await
    }
}
