mod arithmetic_color;
mod strips;
mod ws2812_driver;

use defmt::{unwrap, warn};
use embassy_stm32::{
    Peri,
    mode::Async,
    peripherals::{DMA2_CH3, PA7, SPI1},
    spi::{self, Spi, mode::Master},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, watch::Watch};
use embassy_time::{Duration, Ticker};
use smart_leds::{SmartLedsWriteAsync, colors};

use crate::{
    imu::IMU,
    irqs::Irqs,
    led_strip::{
        arithmetic_color::ArithmeticColor,
        strips::{Amps, LedStrip},
        ws2812_driver::{DRIVER_FREQ, Ws2812},
    },
    monitor::VBAT,
};

const NUM_LEDS: usize = 36;
const MAX_BRIGHTNESS: u8 = 48;
const CURRENT_LIMIT: Amps = Amps(0.400);

pub static STRIP_STATE: Watch<CriticalSectionRawMutex, StripState, 8> =
    Watch::new_with(StripState::Wheel);

#[derive(Debug, Clone, Copy)]
pub enum StripState {
    Wheel,
    ShowBattery,
    White,
    Off,
    Overcurrent,
}

pub fn setup_strip(
    peri: Peri<'static, SPI1>,
    mosi: Peri<'static, PA7>,
    tx_dma: Peri<'static, DMA2_CH3>,
) -> Spi<'static, Async, Master> {
    let mut spi_config = spi::Config::default();
    spi_config.frequency = DRIVER_FREQ;
    Spi::new_txonly_nosck(peri, mosi, tx_dma, Irqs, spi_config)
}

#[embassy_executor::task]
pub async fn led_strip_task(spi: Spi<'static, Async, Master>) {
    let mut driver: Ws2812<_, { NUM_LEDS + 1 }> = Ws2812::new(spi);

    let mut imu = unwrap!(IMU.receiver());
    let mut vbat = unwrap!(VBAT.receiver());
    let mut state = unwrap!(STRIP_STATE.receiver()); // starts with default

    imu.get().await;

    let mut ticker = Ticker::every(Duration::from_hz(60));
    let mut strip = LedStrip::<NUM_LEDS>::new();
    loop {
        match state.get().await {
            StripState::Wheel => {
                let t = imu.get().await.acc[0].abs() * 256f32;
                strip.wheel(t, 8.0);
            }
            StripState::ShowBattery => {
                let voltage_percent = (vbat.get().await - 3.3) / (4.8 - 3.3);
                strip.slider(
                    voltage_percent,
                    colors::GREEN.scaled(0.6),
                    colors::RED.scaled(0.4),
                );
            }
            StripState::Off => {
                strip.fill(colors::BLACK);
            }
            StripState::White => {
                strip.fill(colors::WHITE);
            }
            StripState::Overcurrent => {
                strip.symmetric_map(|i| {
                    if i % 2 == 0 {
                        colors::RED.scaled(0.3)
                    } else {
                        colors::BLACK.scaled(0.3)
                    }
                });
            }
        }

        let (current_draw, leds) = strip.leds(MAX_BRIGHTNESS);
        if current_draw > CURRENT_LIMIT {
            STRIP_STATE.sender().send(StripState::Overcurrent);
            warn!(
                "Overcurrent: requested frame drawing current {} (greater than limit {})",
                current_draw, &CURRENT_LIMIT
            );
        } else {
            driver.write(leds).await.ok();
        }

        ticker.next().await;
    }
}
