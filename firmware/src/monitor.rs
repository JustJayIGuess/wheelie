//! Manage monitoring peripherals, i.e., MCU temperature sensor, battery voltage.
//! [`VBAT`] and [`STM32_TEMP`] are exposed and give latest readings of their
//! respective measurements.

use defmt::{info, warn};
use embassy_stm32::{
    Peri,
    adc::{self, Adc, SampleTime, Temperature, VrefInt},
    peripherals::{ADC1, PA2},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, watch::Watch};
use embassy_time::{Duration, Ticker, Timer};

use crate::led_strip::{STRIP_STATE, StripState};

/// The latest voltage reading of the battery, in Volts.
pub static VBAT: Watch<CriticalSectionRawMutex, f32, 4> = Watch::new();
/// The latest temperature reading of the MCU, in degrees Celsius.
pub static STM32_TEMP: Watch<CriticalSectionRawMutex, f32, 4> = Watch::new();

const VREFINT_CAL: *const u16 = 0x1FFF_7A2A as *const u16;
const TS_CAL1: *const u16 = 0x1FFF_7A2C as *const u16; // 30 °C
const TS_CAL2: *const u16 = 0x1FFF_7A2E as *const u16; // 110 °C
const SAMPLES: usize = 16;
const MIN_VOLTAGE: f32 = 3.3;

/// Task that continuously monitors the state of the board and battery (temp and supply voltage).
#[embassy_executor::task]
pub async fn monitor_task(
    mut adc: Adc<'static, ADC1>,
    mut vbat_ch: Peri<'static, PA2>,
    mut temp_ch: Temperature,
    mut vref_ch: VrefInt,
) {
    let mut ticker = Ticker::every(Duration::from_secs(1));
    let vbat_sender = VBAT.sender();
    let temp_sender = STM32_TEMP.sender();

    let (vref_cal, ts_cal1, ts_cal2) = unsafe {
        (
            f32::from(VREFINT_CAL.read_volatile()),
            f32::from(TS_CAL1.read_volatile()),
            f32::from(TS_CAL2.read_volatile()),
        )
    };

    // Ensure temp sensor has started up
    Timer::after_micros(10).await;

    loop {
        // Collect samples
        let (mut vref_sum, mut temp_sum, mut vbat_sum) = (0u32, 0u32, 0u32);
        for _ in 0..SAMPLES {
            vref_sum += u32::from(Adc::blocking_read(
                &mut adc,
                &mut vref_ch,
                SampleTime::CYCLES480,
            ));
            temp_sum += u32::from(Adc::blocking_read(
                &mut adc,
                &mut temp_ch,
                SampleTime::CYCLES480,
            ));
            vbat_sum += u32::from(Adc::blocking_read(
                &mut adc,
                &mut vbat_ch,
                SampleTime::CYCLES480,
            ));
        }
        let vref_raw = vref_sum as f32 / SAMPLES as f32;
        let temp_raw = temp_sum as f32 / SAMPLES as f32;
        let vbat_raw = vbat_sum as f32 / SAMPLES as f32;

        // Compensate for vref
        let vdda = vref_cal / vref_raw * adc::VREF_CALIB_MV as f32 / 1000.0;
        let vbat = vbat_raw * vdda / 4095.0 * 2.0;
        let temp_3v3 = temp_raw * vref_cal / vref_raw;
        let temp = 30.0 + (temp_3v3 - ts_cal1) * 80.0 / (ts_cal2 - ts_cal1);

        vbat_sender.send(vbat);
        temp_sender.send(temp);
        info!("Vbat: {} V, temp: {} C", &vbat, &temp);

        // Turn off the strip if battery is low.
        if vbat < MIN_VOLTAGE {
            STRIP_STATE.sender().send(StripState::PowerDown);
            warn!(
                "Turning off LED strip as Vbat dropped below {}.",
                &MIN_VOLTAGE
            );
        }

        ticker.next().await;
    }
}
