//! Program start. Configures the clock and starts tasks for each component

#![no_std]
#![no_main]
#![deny(missing_docs)]

pub mod buttons;
pub mod imu;
pub mod irqs;
pub mod led_strip;
pub mod monitor;
pub mod sd_card;

use defmt::{expect, unwrap, warn};
use embassy_executor::Spawner;
use embassy_stm32::Config;
use embassy_stm32::adc::Adc;
use embassy_stm32::exti::ExtiInput;
use embassy_stm32::gpio::{Level, Output, Pull, Speed};
use embassy_stm32::rcc::{
    AHBPrescaler, APBPrescaler, Pll, PllMul, PllPDiv, PllPreDiv, PllQDiv, PllRDiv, PllSource,
    Sysclk,
};
use embassy_time::{Duration, Ticker};

use {defmt_rtt as _, panic_probe as _};

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_stm32::init(clock_config());

    // Power LED, active low
    let _pwr_led = Output::new(p.PB12, Level::Low, Speed::Low);

    // IMU
    let imu = expect!(
        imu::setup_imu(p.I2C1, p.PB6, p.PB7, p.DMA1_CH1, p.DMA1_CH0).await,
        "Unable to connect to IMU!"
    );
    spawner.spawn(unwrap!(imu::imu_task(imu)));
    spawner.spawn(unwrap!(imu::imu_comms_task()));

    // Battery/Temp Monitor
    let adc = Adc::new(p.ADC1);
    let vbat_channel = p.PA2;
    let temp_channel = adc.enable_temperature();
    let vref_channel = adc.enable_vrefint();
    spawner.spawn(unwrap!(monitor::monitor_task(
        adc,
        vbat_channel,
        temp_channel,
        vref_channel
    )));

    // User keys
    let usr_1 = ExtiInput::new(p.PB0, p.EXTI0, Pull::Up, irqs::Irqs);
    let usr_2 = ExtiInput::new(p.PB1, p.EXTI1, Pull::Up, irqs::Irqs);
    let recording_led = Output::new(p.PB14, Level::High, Speed::Low);
    spawner.spawn(unwrap!(buttons::usr_1_task(usr_1)));
    spawner.spawn(unwrap!(buttons::usr_2_task(usr_2, recording_led)));

    // SDIO
    if let Some(sd) = sd_card::setup_sd(
        p.SDIO, p.DMA2_CH6, p.PB15, p.PA6, p.PB4, p.PA8, p.PA9, p.PB5,
    )
    .await
    {
        spawner.spawn(unwrap!(sd_card::sd_task(sd)));
    } else {
        warn!("Unable to connect to SD Card.");
        spawner.spawn(unwrap!(sd_card::sd_dummy_task()));
    }

    // LED Strip
    let spi = led_strip::setup_strip(p.SPI1, p.PA7, p.DMA2_CH3);
    spawner.spawn(unwrap!(led_strip::led_strip_task(spi)));

    // Indicator LED
    let mut status_led = Output::new(p.PB13, Level::High, Speed::Low);
    let mut ticker = Ticker::every(Duration::from_millis(500));
    loop {
        status_led.toggle();
        ticker.next().await;
    }
}

/// Configure the clock to allow SPI1 to run at 3.2MHz for WS2812 communication.
fn clock_config() -> Config {
    let mut config = Config::default();

    config.rcc.ahb_pre = AHBPrescaler::DIV1;
    config.rcc.apb1_pre = APBPrescaler::DIV2;
    config.rcc.apb2_pre = APBPrescaler::DIV8;
    config.rcc.hsi = true;
    config.rcc.ls.lsi = true;
    config.rcc.ls.rtc = embassy_stm32::rcc::RtcClockSource::LSI;
    config.rcc.mux.rtcsel = embassy_stm32::rcc::RtcClockSource::LSI;
    config.rcc.mux.clk48sel = embassy_stm32::rcc::mux::Clk48sel::PLL1_Q;
    config.rcc.mux.sdiosel = embassy_stm32::rcc::mux::Sdiosel::SYS;
    config.rcc.pll = Some(Pll {
        prediv: PllPreDiv::DIV10,
        mul: PllMul::MUL64,
        divp: Some(PllPDiv::DIV2),
        divq: Some(PllQDiv::DIV4),
        divr: None,
    });
    config.rcc.pll_src = PllSource::HSI;
    config.rcc.plli2s = Some(Pll {
        prediv: PllPreDiv::DIV16,
        mul: PllMul::MUL192,
        divp: None,
        divq: None,
        divr: Some(PllRDiv::DIV2),
    });
    config.rcc.sys = Sysclk::PLL1_P;
    config.enable_debug_during_sleep = true;

    config
}
