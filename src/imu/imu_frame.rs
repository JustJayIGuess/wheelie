use crate::imu::{DataSample, UninitialisedError};

#[derive(Debug, Clone, Copy, defmt::Format, Default)]
pub struct ImuFrame {
    /// Acceleration, in `g`s
    pub acc: Option<[f32; 3]>,
    /// Angular velocity, in rad/s
    pub gyro: Option<[f32; 3]>,
    /// Onboard attitude estimate
    pub game_rotation: Option<[f32; 4]>,
    /// Onboard gravity estimate
    pub gravity: Option<[f32; 3]>,
    /// IMU temp, in degrees C
    pub temp: Option<f32>,
    /// Milliseconds since startup
    pub timestamp: Option<u32>,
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

impl DataSample<16> for ImuFrame {
    fn serialise(&self) -> Result<[u32; 16], UninitialisedError> {
        let Some(acc) = self.acc else {
            return Err(UninitialisedError);
        };
        let Some(gyro) = self.gyro else {
            return Err(UninitialisedError);
        };
        let Some(temp) = self.temp else {
            return Err(UninitialisedError);
        };
        let Some(timestamp) = self.timestamp else {
            return Err(UninitialisedError);
        };
        let Some(game_rotation) = self.game_rotation else {
            return Err(UninitialisedError);
        };
        let Some(gravity) = self.gravity else {
            return Err(UninitialisedError);
        };
        Ok([
            0u32,
            timestamp,
            temp.to_bits(),
            acc[0].to_bits(),
            acc[1].to_bits(),
            acc[2].to_bits(),
            gyro[0].to_bits(),
            gyro[1].to_bits(),
            gyro[2].to_bits(),
            game_rotation[0].to_bits(),
            game_rotation[1].to_bits(),
            game_rotation[2].to_bits(),
            game_rotation[3].to_bits(),
            gravity[0].to_bits(),
            gravity[1].to_bits(),
            gravity[2].to_bits(),
        ])
    }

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
