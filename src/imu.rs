use defmt::unwrap;
use embassy_stm32::{
    Peri,
    gpio::{Flex, Pin, Pull, Speed},
    i2c::{I2c, Master},
    mode::Async,
    peripherals::{DMA1_CH0, DMA1_CH1, I2C1, PB6, PB7},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, watch::Watch};
use embassy_time::{Delay, Duration, Instant, Ticker, Timer};
use lsm6dsv::{AccelMode, DataRate, GyroFullScale, GyroMode, I2cInterface, asynch::Lsm6dsv};

use crate::{
    irqs::Irqs,
    sd_card::{SD_CHANNEL, SD_SOURCE},
};

pub static IMU: Watch<CriticalSectionRawMutex, ImuData, 5> = Watch::new();

const SMOOTHING_ALPHA: f32 = 0.2;

/// Where `N` is the number of `u32`s that this data serialises to.
pub trait DataSample<const N: usize> {
    /// Number of `u32`s that this data serialises to.
    const SERIALISED_U32S: usize = N;

    /// Serialise the data sample into `N` `u32`s.
    fn serialise(&self) -> [u32; N];
}

#[derive(Debug, Clone, Copy)]
pub struct ImuData {
    /// Acceleration, in `g`s
    pub acc: [f32; 3],
    /// Angular velocity, in rad/s
    pub gyro: [f32; 3],
    /// IMU temp, in degrees C
    pub temp: f32,
    /// Milliseconds since startup
    pub timestamp: u32,
}

impl ImuData {
    /// Dummy data point indicating start of recording.
    pub fn start() -> Self {
        Self {
            acc: [0f32; 3],
            gyro: [0f32; 3],
            temp: 0f32,
            timestamp: u32::MAX - 1,
        }
    }

    /// Dummy data point indicating end of recording.
    pub fn end() -> Self {
        Self {
            acc: [0f32; 3],
            gyro: [0f32; 3],
            temp: 0f32,
            timestamp: u32::MAX,
        }
    }
}

impl DataSample<8> for ImuData {
    fn serialise(&self) -> [u32; 8] {
        [
            self.acc[0].to_bits(),
            self.acc[1].to_bits(),
            self.acc[2].to_bits(),
            self.gyro[0].to_bits(),
            self.gyro[1].to_bits(),
            self.gyro[2].to_bits(),
            self.temp.to_bits(),
            self.timestamp,
        ]
    }
}

pub trait Smoothing: Sized {
    fn smooth_with_alpha(new: Self, old: Self, alpha: f32) -> Self;
}

impl Smoothing for f32 {
    fn smooth_with_alpha(new: Self, old: Self, alpha: f32) -> Self {
        alpha * new + (1.0 - alpha) * old
    }
}

impl Smoothing for [f32; 3] {
    fn smooth_with_alpha(new: Self, old: Self, alpha: f32) -> Self {
        [
            f32::smooth_with_alpha(new[0], old[0], alpha),
            f32::smooth_with_alpha(new[1], old[0], alpha),
            f32::smooth_with_alpha(new[2], old[0], alpha),
        ]
    }
}

impl Smoothing for ImuData {
    fn smooth_with_alpha(new: Self, old: Self, alpha: f32) -> Self {
        Self {
            acc: <[f32; 3]>::smooth_with_alpha(new.acc, old.acc, alpha),
            gyro: <[f32; 3]>::smooth_with_alpha(new.gyro, old.gyro, alpha),
            temp: f32::smooth_with_alpha(new.temp, old.temp, alpha),
            timestamp: new.timestamp,
        }
    }
}

pub async fn setup_imu(
    peri: Peri<'static, I2C1>,
    mut scl: Peri<'static, PB6>,
    mut sda: Peri<'static, PB7>,
    tx: Peri<'static, DMA1_CH1>,
    rx: Peri<'static, DMA1_CH0>,
) -> Lsm6dsv<I2cInterface<I2c<'static, Async, Master>>> {
    recover_i2c_bus(scl.reborrow(), sda.reborrow()).await;

    let imu_i2c = I2c::new(peri, scl, sda, tx, rx, Irqs, Default::default());
    let mut imu = Lsm6dsv::new(imu_i2c);
    unwrap!(imu.reset(&mut Delay).await.ok());
    unwrap!(
        imu.set_accel_full_scale(lsm6dsv::AccelFullScale::G4)
            .await
            .ok()
    );
    unwrap!(imu.set_gyro_full_scale(GyroFullScale::Dps500).await.ok());
    unwrap!(
        imu.set_accel_mode(DataRate::Hz120, AccelMode::HighPerformance)
            .await
            .ok()
    );
    unwrap!(
        imu.set_gyro_mode(DataRate::Hz120, GyroMode::HighPerformance)
            .await
            .ok()
    );
    imu
}

pub async fn recover_i2c_bus(scl: Peri<'_, impl Pin>, sda: Peri<'_, impl Pin>) {
    let mut scl = Flex::new(scl);
    let mut sda = Flex::new(sda);

    // Release both lines high (open-drain) and enable pull-ups in case external ones are weak
    scl.set_high();
    sda.set_high();
    scl.set_as_input_output_pull(Speed::Low, Pull::Up);
    sda.set_as_input_output_pull(Speed::Low, Pull::Up);

    Timer::after(Duration::from_micros(10)).await;

    // Pulse SCL up to 9 times if SDA is held low by a peripheral
    for _ in 0..9 {
        if sda.is_high() {
            break;
        }
        scl.set_low();
        Timer::after(Duration::from_micros(10)).await;
        scl.set_high();
        Timer::after(Duration::from_micros(10)).await;
    }

    // Generate a STOP condition: SDA low -> SCL high -> SDA high
    sda.set_low();
    Timer::after(Duration::from_micros(10)).await;
    scl.set_high();
    Timer::after(Duration::from_micros(10)).await;
    sda.set_high();
    Timer::after(Duration::from_micros(10)).await;
}

#[embassy_executor::task]
pub async fn imu_task(mut imu: Lsm6dsv<I2cInterface<I2c<'static, Async, Master>>>) {
    let mut ticker = Ticker::every(Duration::from_hz(100));
    let imu_sender = IMU.sender();
    let sd_channel = SD_CHANNEL.sender();
    let mut imu_receiver = unwrap!(IMU.receiver());
    let mut sd_source = unwrap!(SD_SOURCE.receiver());

    loop {
        ticker.next().await;
        if imu.status().await.map_or(false, |s| s.xlda()) {
            let Ok(acc) = imu.read_acceleration().await.map(|a| a.g()) else {
                continue;
            };
            let Ok(gyro) = imu
                .read_angular_rate()
                .await
                .map(|a| a.radians_per_second())
            else {
                continue;
            };
            let Ok(temp) = imu.read_temperature().await.map(|t| t.celsius()) else {
                continue;
            };
            let timestamp = Instant::now().as_millis() as u32;

            let new = ImuData {
                acc,
                gyro,
                temp,
                timestamp,
            };
            let old = imu_receiver.try_get().unwrap_or(new);

            imu_sender.send(ImuData::smooth_with_alpha(new, old, SMOOTHING_ALPHA));
            match sd_source.get().await {
                crate::sd_card::SDSource::None => {}
                crate::sd_card::SDSource::IMU => {
                    sd_channel.send(new).await;
                }
            }
        }
    }
}
