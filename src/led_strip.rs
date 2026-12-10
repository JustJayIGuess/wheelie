use core::marker::PhantomData;

use defmt::unwrap;
use embassy_stm32::{
    Peri,
    mode::Async,
    peripherals::{DMA2_CH3, PA7, SPI1},
    spi::{self, Spi, mode::Master},
    time::Hertz,
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, watch::Watch};
use embassy_time::{Duration, Ticker};
use embedded_hal_async::spi::{ErrorType, SpiBus};
use smart_leds::{RGB8, SmartLedsWriteAsync, brightness};

use crate::{
    imu::IMU,
    irqs::Irqs,
    led_strip,
    monitor::VBAT,
};

// use embedded_hal_async::spi::{ErrorType, SpiBus};
// use smart_leds_trait::{SmartLedsWriteAsync, RGB8};

const PATTERNS: [u8; 4] = [0b1000_1000, 0b1000_1110, 0b1110_1000, 0b1110_1110];
const CHANNEL_MAX_CURRENT: f32 = 0.02;
const CURRENT_LIMIT: f32 = 0.8;
const NUM_LEDS: usize = 36;


pub static STRIP_STATE: Watch<CriticalSectionRawMutex, State, 8> = Watch::new_with(State::Normal);

#[derive(Debug, Clone, Copy)]
pub enum State {
    Normal,
    ShowBattery,
}


pub fn setup_spi(
    peri: Peri<'static, SPI1>,
    mosi: Peri<'static, PA7>,
    tx_dma: Peri<'static, DMA2_CH3>,
) -> Spi<'static, Async, Master> {
    // 4 spi bits at 3.2MHz -> 1 ws2812b data bit at 800 kHz
    let mut spi_config = spi::Config::default();
    spi_config.frequency = Hertz(3_200_000);
    Spi::new_txonly_nosck(peri, mosi, tx_dma, Irqs, spi_config)
}

#[embassy_executor::task]
pub async fn led_strip_task(spi: Spi<'static, Async, Master>) {
    let mut ws: Ws2812<_, Grb, { NUM_LEDS + 1 }> = Ws2812::new(spi);
    let mut data = [RGB8::default(); NUM_LEDS];
    let mut ticker = Ticker::every(Duration::from_hz(60));
    let mut imu = unwrap!(IMU.receiver());
    let mut vbat = unwrap!(VBAT.receiver());
    let mut state = unwrap!(STRIP_STATE.receiver()); // starts with default
    imu.get().await;
    loop {
        match state.get().await {
            State::Normal => {
                let t = imu.get().await.acc[0] * 256f32;
                for (i, d) in data.iter_mut().enumerate() {
                    *d = led_strip::wheel(((t + i as f32 * 10f32) as u8) & 255u8);
                }
            }
            State::ShowBattery => {
                let voltage_percent = (vbat.get().await - 3.3) / (4.8 - 3.3);
                let num_leds = (NUM_LEDS as f32 * voltage_percent) as usize;
                for (i, d) in data.iter_mut().enumerate() {
                    *d = if i <= num_leds {
                        (0, 100, 0).into()
                    } else {
                        (100, 0, 0).into()
                    };
                }
            }
        }

        ws.write(brightness(data.iter().cloned(), 20)).await.ok();
        ticker.next().await;
    }
}

/// Trait for color order reordering
pub trait OrderedColors {
    fn order(color: RGB8) -> [u8; 3];
}

// pub struct FrameInfo {
//     current_draw: f32,
//     inductor_peak_current: f32,
// }

/// Marker struct for RGB order
pub struct Rgb;

/// Marker struct for GRB order
pub struct Grb;

impl OrderedColors for Rgb {
    fn order(color: RGB8) -> [u8; 3] {
        [color.r, color.g, color.b]
    }
}

impl OrderedColors for Grb {
    fn order(color: RGB8) -> [u8; 3] {
        [color.g, color.r, color.b]
    }
}

/// N = NUM_LEDS + 1 (need extra for padding!)
pub struct Ws2812<SPI: SpiBus<u8>, C: OrderedColors, const N: usize> {
    spi: SPI,
    encoded: [[u8; 12]; N],
    _color_order: PhantomData<C>,
}

impl<SPI: SpiBus<u8>, C: OrderedColors, const N: usize> Ws2812<SPI, C, N> {
    /// Create a new WS2812 driver, with the given SPI bus
    /// Colors default to RGB order
    pub fn new(spi: SPI) -> Self {
        Self {
            spi,
            encoded: [Default::default(); N],
            _color_order: PhantomData,
        }
    }
}

impl<SPI, E, C: OrderedColors, const N: usize> SmartLedsWriteAsync for Ws2812<SPI, C, N>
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
        let mut current_draw: f32 = 0.;
        for (encoded, rgb8) in self.encoded.iter_mut().skip(1).zip(iter) {
            let color = C::order(rgb8.into());
            for (i, mut channel) in color.into_iter().enumerate() {
                current_draw += CHANNEL_MAX_CURRENT * (channel as f32) / 256.0;
                if current_draw > CURRENT_LIMIT {
                    channel = 0u8;
                }
                for ii in 0..4 {
                    let pattern_idx = ((channel & 0b1100_0000) >> 6) as usize;
                    encoded[i * 4 + ii] = PATTERNS[pattern_idx];
                    channel <<= 2;
                }
            }
        }
        self.spi.write(self.encoded.as_flattened()).await?;
        let blank = [0u8; 140];
        self.spi.write(&blank).await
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
