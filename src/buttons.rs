use crate::{
    imu::{DataSample, ImuData},
    led_strip::{STRIP_STATE, StripState},
    sd_card::{self, SD_CHANNEL, SD_SOURCE, SDSource},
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
            StripState::Overcurrent => StripState::Overcurrent,
        });
    }
}

#[embassy_executor::task]
pub async fn usr_2_task(pin: ExtiInput<'static, Async>, mut indicator: Output<'static>) {
    let mut debounced = DebouncedButton::new(pin, Duration::from_millis(20));
    loop {
        debounced.wait_for_press().await;
        let sd_source = unwrap!(SD_SOURCE.try_get());
        let sd_channel = SD_CHANNEL.sender();
        SD_SOURCE.sender().send(match sd_source {
            SDSource::None => {
                indicator.set_low(); // active low
                sd_channel.send(ImuData::start()).await;
                SDSource::IMU
            }
            SDSource::IMU => {
                indicator.set_high();
                // Flush the channel.
                for _ in 0..(sd_card::SD_BLOCK_SIZE as usize / ImuData::SERIALISED_U32S) {
                    sd_channel.send(ImuData::end()).await;
                }
                SDSource::None
            }
        });
        info!("Button 2 pressed.");
    }
}
