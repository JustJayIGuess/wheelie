//! Functionality relating to IMU data entries.

use postcard_bindgen::PostcardBindings;
use serde::{Deserialize, Serialize};

/// Where `N` is the number of bytes that this data serialises to.
pub trait DataFrame<const N: usize> {
    /// Returns true when the sample is ready to be recorded.
    fn ready(&self) -> bool;
}

/// A frame of data collected from the IMU.
///
/// Each parameter may be [`None`], indicating that that piece of data
/// has not been collected yet, or [`Some`] with the data contained.
#[derive(Debug, Clone, Copy, defmt::Format, Default, Serialize, Deserialize, PostcardBindings)]
pub struct ImuFrame {
    /// Acceleration, in `g`s
    pub acc: Option<[f32; 3]>,
    /// Angular velocity, in rad/s
    pub gyro: Option<[f32; 3]>,
    /// Onboard attitude estimate
    pub game_rotation: Option<[f32; 3]>,
    /// Onboard gravity estimate
    pub gravity: Option<[f32; 3]>,
    /// IMU temp, in degrees C
    pub temp: Option<f32>,
    /// Milliseconds since startup
    pub timestamp: Option<u64>,
}

impl ImuFrame {
    /// Return a frame with no parameters yet measured.
    pub const fn none() -> Self {
        Self {
            acc: None,
            gyro: None,
            game_rotation: None,
            gravity: None,
            temp: None,
            timestamp: None,
        }
    }

    /// Mark all parameters as [`None`], indicating that they haven't
    /// been measured yet.
    pub fn reset(&mut self) {
        self.acc = None;
        self.gyro = None;
        self.game_rotation = None;
        self.gravity = None;
        self.temp = None;
        self.timestamp = None;
    }
}

impl DataFrame<64> for ImuFrame {
    fn ready(&self) -> bool {
        matches!(
            self,
            Self {
                acc: Some(_),
                gyro: Some(_),
                game_rotation: Some(_),
                gravity: Some(_),
                temp: Some(_),
                // The timestamp is filled right before the frame is written
                // to the SD card.
                timestamp: _
            }
        )
    }
}
