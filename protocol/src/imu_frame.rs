use postcard_bindgen::PostcardBindings;
use serde::{Deserialize, Serialize};

/// Where `N` is the number of bytes that this data serialises to.
pub trait DataFrame<const N: usize> {
    /// Returns true when the sample is ready to be recorded.
    fn ready(&self) -> bool;
}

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

    pub fn reset(&mut self) {
        self.acc = None;
        self.gyro = None;
        self.game_rotation = None;
        self.gravity = None;
        self.temp = None;
        self.timestamp = None;
    }
}

// impl Serialisable<12> for [f32; 3] {
//     fn serialise(&self) -> [u8; 12] {
//         let mut buf = [0u8; 12];
//         for (chunk, data) in buf.chunks_exact_mut(4).zip(self) {
//             chunk.copy_from_slice(&data.to_le_bytes());
//         }
//         buf
//     }
// }

// impl Serialisable<16> for [f32; 4] {
//     fn serialise(&self) -> [u8; 16] {
//         let mut buf = [0u8; 16];
//         for (chunk, data) in buf.chunks_exact_mut(4).zip(self) {
//             chunk.copy_from_slice(&data.to_le_bytes());
//         }
//         buf
//     }
// }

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
                timestamp: _
            }
        )
    }
}
