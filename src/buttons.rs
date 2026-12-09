use crate::state::{STATE, State};

use defmt::{info, unwrap};
use embassy_stm32::{exti::ExtiInput, mode::Async};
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
        let state = unwrap!(STATE.try_get());
        STATE.sender().send(match state {
            State::Normal => State::ShowBattery,
            State::ShowBattery => State::Normal,
        });
    }
}

#[embassy_executor::task]
pub async fn usr_2_task(pin: ExtiInput<'static, Async>) {
    let mut debounced = DebouncedButton::new(pin, Duration::from_millis(20));
    loop {
        debounced.wait_for_press().await;
        info!("Button 2 pressed.");
    }
}
