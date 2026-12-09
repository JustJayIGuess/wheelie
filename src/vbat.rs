use embassy_stm32::{
    Peri,
    adc::{Adc, SampleTime},
    peripherals::{ADC1, PA2},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, watch::Watch};
use embassy_time::{Duration, Ticker};

pub static VBAT: Watch<CriticalSectionRawMutex, f32, 4> = Watch::new();

#[embassy_executor::task]
pub async fn vbat_task(mut adc: Adc<'static, ADC1>, mut pin: Peri<'static, PA2>) {
    let mut ticker = Ticker::every(Duration::from_secs(10));
    let sender = VBAT.sender();

    loop {
        let v_bat = 2.0 * 3.3 / 4096.0
            * Adc::blocking_read(&mut adc, &mut pin, SampleTime::CYCLES144) as f32;
        sender.send(v_bat);
        ticker.next().await;
    }
}
