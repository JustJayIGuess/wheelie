//! Interrupt handlers for the peripherals in use on the board.
//! The code in this file ensures that the desired configuration is satisfiable at
//! compile time.

use embassy_stm32::{bind_interrupts, dma, exti, i2c, interrupt, peripherals, sdmmc};

bind_interrupts!(
    /// Contains information about the interrupt handler configuration on the board.
    pub struct Irqs {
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
