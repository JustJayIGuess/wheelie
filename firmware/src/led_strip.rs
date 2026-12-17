//! Functionality relating to the WS2812 LED strip.

pub mod arithmetic_color;
pub mod strips;
pub mod ws2812_driver;

use defmt::{unwrap, warn};
use embassy_stm32::{
    Peri,
    mode::Async,
    peripherals::{DMA2_CH3, PA7, SPI1},
    spi::{self, Spi, mode::Master},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, watch::Watch};
use embassy_time::{Duration, Ticker, Timer};
use smart_leds::{SmartLedsWriteAsync, colors};

use crate::{
    imu::GRAVITY,
    irqs::Irqs,
    led_strip::{
        arithmetic_color::ArithmeticColor,
        strips::{Amps, LedStrip},
        ws2812_driver::{DRIVER_FREQ, Ws2812},
    },
    monitor::VBAT,
};

const NUM_LEDS: usize = 72;
const MAX_BRIGHTNESS: u8 = 24;
const CURRENT_LIMIT: Amps = Amps(0.400);

/// The current state of the LED strip, i.e., what its displaying at the moment.
pub static STRIP_STATE: Watch<CriticalSectionRawMutex, StripState, 8> =
    Watch::new_with(StripState::Wheel);

/// The possible states of the LED strip.
#[derive(Debug, Clone, Copy)]
pub enum StripState {
    /// Display a rainbow wheel controlled by the X rotation of the board.
    Wheel,
    /// Display the battery voltage.
    ShowBattery,
    /// Display all white.
    White,
    /// Turn all LEDs off.
    Off,
    /// Display the dim low-power pattern to indicate that the firmware intervened to
    /// prevent damage to the power supply.
    PowerDown,
}

/// Set up the WS2812 spi communication peripheral
pub fn setup_strip(
    peri: Peri<'static, SPI1>,
    mosi: Peri<'static, PA7>,
    tx_dma: Peri<'static, DMA2_CH3>,
) -> Spi<'static, Async, Master> {
    let mut spi_config = spi::Config::default();
    spi_config.frequency = DRIVER_FREQ;
    let spi = Spi::new_txonly_nosck(peri, mosi, tx_dma, Irqs, spi_config);
    // Pull down spi line when idle
    embassy_stm32::pac::GPIOA.pupdr().modify(|w| {
        w.set_pupdr(7, embassy_stm32::pac::gpio::vals::Pupdr::PULL_DOWN);
    });
    spi
}

/// Task that continuously controls the LED strip to match the current [`STRIP_STATE`].
#[embassy_executor::task]
pub async fn led_strip_task(spi: Spi<'static, Async, Master>) {
    let mut driver: Ws2812<_, { NUM_LEDS + 1 }> = Ws2812::new(spi);
    let mut strip = LedStrip::<NUM_LEDS>::new();
    Timer::after_millis(10).await;
    unwrap!(driver.write(strip.leds(0u8).1).await);

    let mut gravity = unwrap!(GRAVITY.receiver());
    let mut vbat = unwrap!(VBAT.receiver());
    let mut state = unwrap!(STRIP_STATE.receiver());

    // Wait until IMU data starts coming in.
    gravity.get().await;

    let mut ticker = Ticker::every(Duration::from_hz(60));
    loop {
        match state.get().await {
            StripState::Wheel => {
                let t = gravity.get().await[0].abs() / 4.0;
                strip.wheel(t, 8.0);
            }
            StripState::ShowBattery => {
                let voltage_percent = (vbat.get().await - 3.3) / (4.8 - 3.3);
                strip.slider(
                    voltage_percent,
                    colors::GREEN.scaled(0.8),
                    colors::RED.scaled(0.4),
                );
            }
            StripState::Off => {
                strip.fill(colors::BLACK);
            }
            StripState::White => {
                strip.fill(colors::WHITE.scaled(0.6));
            }
            StripState::PowerDown => {
                strip.symmetric_map(|i| {
                    if i % 4 == 0 {
                        colors::RED.scaled(0.5)
                    } else {
                        colors::BLACK
                    }
                });
            }
        }

        let (current_draw, leds) = strip.leds(MAX_BRIGHTNESS);
        if current_draw > CURRENT_LIMIT {
            STRIP_STATE.sender().send(StripState::PowerDown);
            warn!(
                "Overcurrent: requested frame drawing current {} (greater than limit {})",
                current_draw, &CURRENT_LIMIT
            );
        } else {
            unwrap!(driver.write(leds).await);
        }

        ticker.next().await;
    }
}
