//! Listening for and responding to button presses.

use crate::{
    led_strip::{STRIP_STATE, StripState},
    sd_card::{SD_CHANNEL, SD_STATE, SDState},
};

use defmt::unwrap;
use embassy_stm32::{exti::ExtiInput, gpio::Output, mode::Async};
use embassy_time::{Duration, Timer};
use protocol::data_entry::DataEntry;

/// A button that will be debounced in firmware.
pub struct DebouncedButton<'a> {
    pin: ExtiInput<'a, Async>,
    debounce: Duration,
}

impl<'a> DebouncedButton<'a> {
    /// Create a button from GPIO `pin`, debounced by waiting for the duration `debounce`
    /// to elapse after being pressed.
    pub fn new(pin: ExtiInput<'a, Async>, debounce: Duration) -> Self {
        Self { pin, debounce }
    }

    /// Wait until the button is pressed.
    pub async fn wait_for_press(&mut self) {
        loop {
            self.pin.wait_for_falling_edge().await;
            Timer::after(self.debounce).await;
            if self.pin.is_low() {
                return;
            }
        }
    }
}

/// Task for handling usr1 button presses.
#[embassy_executor::task]
pub async fn usr_1_task(pin: ExtiInput<'static, Async>) {
    let mut debounced = DebouncedButton::new(pin, Duration::from_millis(20));
    loop {
        debounced.wait_for_press().await;
        let state = unwrap!(STRIP_STATE.try_get());
        STRIP_STATE.sender().send(match state {
            StripState::Wheel => StripState::ShowBattery,
            StripState::ShowBattery => StripState::White,
            StripState::White => StripState::Off,
            StripState::Off => StripState::Wheel,
            StripState::PowerDown => StripState::PowerDown,
        });
    }
}
/// Task for handling usr2 button presses.
#[embassy_executor::task]
pub async fn usr_2_task(pin: ExtiInput<'static, Async>, mut indicator: Output<'static>) {
    let mut debounced = DebouncedButton::new(pin, Duration::from_millis(20));
    loop {
        debounced.wait_for_press().await;
        let sd_source = unwrap!(SD_STATE.try_get());
        let sd_channel = SD_CHANNEL.sender();
        SD_STATE.sender().send(match sd_source {
            SDState::Idle => {
                indicator.set_low(); // active low
                sd_channel.send(DataEntry::StartRecording).await;
                SDState::Recording
            }
            SDState::Recording => {
                indicator.set_high(); // active low
                sd_channel.send(DataEntry::EndRecording).await;
                SDState::Idle
            }
        });
    }
}
