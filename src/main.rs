#![no_std]
#![no_main]

pub mod buttons;
pub mod imu;
pub mod led_strip;
pub mod sd_card;
pub mod state;
pub mod vbat;

use defmt::{unwrap, warn};
use embassy_executor::Spawner;
use embassy_stm32::adc::Adc;
use embassy_stm32::exti::{self, ExtiInput};
use embassy_stm32::gpio::{Level, Output, Pull, Speed};
use embassy_stm32::rcc::{
    AHBPrescaler, APBPrescaler, Pll, PllMul, PllPDiv, PllPreDiv, PllQDiv, PllRDiv, PllSource,
    Sysclk,
};
use embassy_stm32::{Config, bind_interrupts, dma, interrupt, peripherals};
use embassy_stm32::{i2c, sdmmc};
use embassy_time::{Duration, Ticker};

use {defmt_rtt as _, panic_probe as _};

bind_interrupts!(
    struct Irqs {
        // i2c1
        I2C1_EV => i2c::EventInterruptHandler<peripherals::I2C1>;
        I2C1_ER => i2c::ErrorInterruptHandler<peripherals::I2C1>;
        DMA1_STREAM0 => dma::InterruptHandler<peripherals::DMA1_CH0>;
        DMA1_STREAM1 => dma::InterruptHandler<peripherals::DMA1_CH1>;
        // spi1tx
        DMA2_STREAM3 => dma::InterruptHandler<peripherals::DMA2_CH3>;
        // usr1
        EXTI0 => exti::InterruptHandler<interrupt::typelevel::EXTI0>;
        EXTI1 => exti::InterruptHandler<interrupt::typelevel::EXTI1>;
        // sdio
        SDIO => sdmmc::InterruptHandler<peripherals::SDIO>;
        DMA2_STREAM6 => dma::InterruptHandler<peripherals::DMA2_CH6>;

    }
);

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

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_stm32::init(clock_config());

    // Power LED, active low
    let _pwr_led = Output::new(p.PB12, Level::Low, Speed::Low);

    // IMU
    let imu = imu::setup_imu(p.I2C1, p.PB6, p.PB7, p.DMA1_CH1, p.DMA1_CH0).await;
    spawner.spawn(unwrap!(imu::imu_task(imu)));

    // Battery Monitor
    let adc = Adc::new(p.ADC1);
    spawner.spawn(unwrap!(vbat::vbat_task(adc, p.PA2)));

    // User keys
    let usr_1 = ExtiInput::new(p.PB0, p.EXTI0, Pull::Up, Irqs);
    let usr_2 = ExtiInput::new(p.PB1, p.EXTI1, Pull::Up, Irqs);
    spawner.spawn(unwrap!(buttons::usr_1_task(usr_1)));
    spawner.spawn(unwrap!(buttons::usr_2_task(usr_2)));

    // SDIO
    if let Some(sd) = sd_card::setup_sd(
        p.SDIO, p.DMA2_CH6, p.PB15, p.PA6, p.PB4, p.PA8, p.PA9, p.PB5,
    )
    .await
    {
        spawner.spawn(unwrap!(sd_card::sd_task(sd)));
        spawner.spawn(unwrap!(imu::recording_task()));
    }
    else {
        warn!("Unable to connect to SD Card...");
    }

    // LED Strip
    let spi = led_strip::setup_spi(p.SPI1, p.PA7, p.DMA2_CH3);
    spawner.spawn(unwrap!(led_strip::led_strip_task(spi)));

    // Indicator LED
    let mut status_led = Output::new(p.PB13, Level::Low, Speed::Low);
    let mut ticker = Ticker::every(Duration::from_secs(1));
    loop {
        status_led.toggle();
        ticker.next().await;
    }
}
