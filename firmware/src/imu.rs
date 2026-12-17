//! Communicating with IMU and keeping up-to-date IMU data.
//! Exposes [`IMU_LATEST`] containing the latest IMU data frame, as well as
//! [`GAME_ROTATION`], [`GRAVITY`] and [`GYRO_BIAS`] as edge-computed by the
//! lsm6dsv sensor fusion algorithm.

use defmt::unwrap;
use embassy_stm32::{
    Peri,
    gpio::{Flex, Pin, Pull, Speed},
    i2c::{self, I2c, Master},
    mode::Async,
    peripherals::{DMA1_CH0, DMA1_CH1, I2C1, PB6, PB7},
};
use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex, mutex::Mutex, signal::Signal, watch::Watch,
};
use embassy_time::{Delay, Duration, Instant, Ticker, Timer};
use lsm6dsv::{
    AccelFullScale, AccelMode, AsyncInterface, DataRate, FifoMode, FifoSample, FifoTag,
    GyroFullScale, GyroMode, I2cInterface, Quaternion, SflpDataRate, asynch::Lsm6dsv,
};
use protocol::{
    data_entry::DataEntry,
    imu_frame::{DataFrame, ImuFrame},
};

use crate::{
    irqs::Irqs,
    sd_card::{SD_CHANNEL, SD_STATE, SDState},
};

/// Guaranteed to all be [`Some`] unless no data has been read.
pub static IMU_LATEST: Watch<CriticalSectionRawMutex, ImuFrame, 8> = Watch::new();

/// For building the current frame progressively. [`IMU_CURRENT_NOTIFY`] should be set
/// whenever there is a change to [`IMU_CURRENT`].
static IMU_CURRENT: Mutex<CriticalSectionRawMutex, ImuFrame> = Mutex::new(ImuFrame::none());
static IMU_CURRENT_NOTIFY: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// Normalised quaternion, computed by sensor fusion on the IMU.
pub static GAME_ROTATION: Watch<CriticalSectionRawMutex, Quaternion, 4> = Watch::new();

/// In `mg`s, computed by sensor fusion on the IMU
pub static GRAVITY: Watch<CriticalSectionRawMutex, [f32; 3], 4> = Watch::new();

/// Idk what units this is but probably wont need it :/
pub static GYRO_BIAS: Watch<CriticalSectionRawMutex, [i16; 3], 2> = Watch::new();

const IMU_ODR: DataRate = DataRate::Hz120;
const ACCEL_SCALE: AccelFullScale = AccelFullScale::G4;
const GYRO_SCALE: GyroFullScale = GyroFullScale::Dps500;

type I2cIface = I2cInterface<I2c<'static, Async, Master>>;
type I2cIfaceError = <I2cIface as AsyncInterface>::Error;

/// Set up the IMU peripheral.
///
/// # Errors
/// Returns an [`I2cIface::Error`][`I2cIfaceError`] if communication with the IMU fails.
pub async fn setup_imu(
    peri: Peri<'static, I2C1>,
    mut scl: Peri<'static, PB6>,
    mut sda: Peri<'static, PB7>,
    tx: Peri<'static, DMA1_CH1>,
    rx: Peri<'static, DMA1_CH0>,
) -> Result<Lsm6dsv<I2cIface>, lsm6dsv::Error<I2cIfaceError>> {
    recover_i2c_bus(scl.reborrow(), sda.reborrow()).await;
    let imu_i2c = I2c::new(peri, scl, sda, tx, rx, Irqs, i2c::Config::default());
    let mut imu = Lsm6dsv::new(imu_i2c);
    imu.reset(&mut Delay).await?;
    imu.set_accel_full_scale(ACCEL_SCALE).await?;
    imu.set_gyro_full_scale(GYRO_SCALE).await?;
    imu.set_accel_mode(IMU_ODR, AccelMode::HighPerformance)
        .await?;
    imu.set_gyro_mode(IMU_ODR, GyroMode::HighPerformance)
        .await?;
    imu.set_fifo_mode(FifoMode::Continuous).await?;
    imu.set_sflp(true, SflpDataRate::Hz60).await?;
    imu.set_embedded_fifo_batching(true, true, true, false)
        .await?;

    Ok(imu)
}

/// Task that continuously reads from the IMU.
#[embassy_executor::task]
pub async fn imu_task(mut imu: Lsm6dsv<I2cInterface<I2c<'static, Async, Master>>>) {
    let game_rot_sender = GAME_ROTATION.sender();
    let gravity_sender = GRAVITY.sender();
    let gyro_bias_sender = GYRO_BIAS.sender();

    let mut ticker = Ticker::every(Duration::from_hz(100));
    loop {
        ticker.next().await;
        if imu.status().await.is_ok_and(|s| s.xlda()) {
            if let Ok(acc) = imu.read_acceleration().await.map(|a| a.g()) {
                let mut frame = IMU_CURRENT.lock().await;
                frame.acc = Some(acc);
            }
            if let Ok(gyro) = imu
                .read_angular_rate()
                .await
                .map(|a| a.radians_per_second())
            {
                let mut frame = IMU_CURRENT.lock().await;
                frame.gyro = Some(gyro);
            }
            if let Ok(temp) = imu.read_temperature().await.map(|t| t.celsius()) {
                let mut frame = IMU_CURRENT.lock().await;
                frame.temp = Some(temp);
            }
        }
        IMU_CURRENT_NOTIFY.signal(());

        while let Ok(w) = imu.read_fifo_word().await {
            if matches!(w.tag, FifoTag::Empty) {
                break;
            }
            match w.decode(ACCEL_SCALE, GYRO_SCALE) {
                FifoSample::GameRotation(q) => {
                    let mut frame = IMU_CURRENT.lock().await;
                    frame.game_rotation = Some([q.x, q.y, q.z]);
                    game_rot_sender.send(q);
                }
                FifoSample::Gravity(g) => {
                    let mut frame = IMU_CURRENT.lock().await;
                    frame.gravity = Some(g);
                    gravity_sender.send(g);
                }
                FifoSample::GyroBias(v) => gyro_bias_sender.send(v),
                _ => {}
            }
        }
        IMU_CURRENT_NOTIFY.signal(());
    }
}

/// Task that continuously dispatches IMU data to the SD card when a full [`DataEntry::ImuFrame`]
/// is complete.
#[embassy_executor::task]
pub async fn imu_comms_task() {
    let sd_channel = SD_CHANNEL.sender();
    let mut sd_state = unwrap!(SD_STATE.receiver());
    let imu_latest = IMU_LATEST.sender();

    loop {
        IMU_CURRENT_NOTIFY.wait().await;
        let mut frame = IMU_CURRENT.lock().await;

        if frame.ready() {
            frame.timestamp = Some(Instant::now().as_micros());
            imu_latest.send(*frame);
            if matches!(sd_state.get().await, SDState::Recording) {
                sd_channel.send(DataEntry::ImuFrame(*frame)).await;
            }
            frame.reset();
        }
    }
}

/// Kinda vibe-coded function to recover a stuck i2c bus. Here just in case it helps,
/// but possibly unnecessary.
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
