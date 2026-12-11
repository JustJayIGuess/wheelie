use crate::{
    imu::{DataSample, ImuFrame},
    led_strip::{STRIP_STATE, StripState},
    sd_card::{self, DataEntry, SD_CHANNEL, SD_STATE, SDState},
};

use defmt::{info, unwrap};
use embassy_stm32::{exti::ExtiInput, gpio::Output, mode::Async};
use embassy_time::{Duration, Timer};

pub struct DebouncedButton<'a> {
    pin: ExtiInput<'a, Async>,
    debounce: Duration,
}

impl<'a> DebouncedButton<'a> {
    pub fn new(pin: ExtiInput<'a, Async>, debounce: Duration) -> Self {
        Self { pin, debounce }
    }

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
                indicator.set_high();
                // Flush the channel so that an SD block is written.
                for _ in 0..=(sd_card::SD_BLOCK_SIZE as usize / ImuFrame::SERIALISED_U32S) {
                    sd_channel.send(DataEntry::EndRecording).await;
                }
                SDState::Idle
            }
        });
        info!("Button 2 pressed.");
    }
}
