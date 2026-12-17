use postcard_bindgen::PostcardBindings;
use serde::{Deserialize, Serialize};

use crate::imu_frame::ImuFrame;

pub const MAX_FRAME_BYTES: usize = 512;

pub struct UninitialisedError;

#[derive(Debug, defmt::Format, Serialize, Deserialize, PostcardBindings)]
pub enum DataEntry {
    StartRecording,
    ImuFrame(ImuFrame),
    EndRecording,
}

impl DataEntry {
    pub fn is_end_header(&self) -> bool {
        match self {
            DataEntry::EndRecording => true,
            _ => false,
        }
    }
}

// impl DataEntry {
//     pub fn encode<'a>(
//         &self,
//         buf: &'a mut [u8; MAX_FRAME_BYTES],
//     ) -> Result<&'a [u8], UninitialisedError> {
//         let len = match self {
//             DataEntry::StartRecording => {
//                 buf[0] = START_HEADER;
//                 1
//             }
//             DataEntry::ImuFrame(imu_frame) => {
//                 buf[0] = IMU_HEADER;
//                 let timestamp = imu_frame.timestamp.ok_or(UninitialisedError)?;
//                 let temp = imu_frame.temp.ok_or(UninitialisedError)?;
//                 let acc = imu_frame.acc.ok_or(UninitialisedError)?;
//                 let gyro = imu_frame.gyro.ok_or(UninitialisedError)?;
//                 let game_rotation = imu_frame.game_rotation.ok_or(UninitialisedError)?;
//                 let gravity = imu_frame.gravity.ok_or(UninitialisedError)?;

//                 buf[0] = IMU_HEADER;
//                 buf[1..9].copy_from_slice(&timestamp.to_le_bytes());
//                 buf[9..13].copy_from_slice(&temp.to_le_bytes());
//                 buf[13..17].copy_from_slice(&acc[0].to_le_bytes());
//                 buf[17..21].copy_from_slice(&acc[1].to_le_bytes());
//                 buf[21..25].copy_from_slice(&acc[2].to_le_bytes());
//                 buf[25..29].copy_from_slice(&gyro[0].to_le_bytes());
//                 buf[29..33].copy_from_slice(&gyro[1].to_le_bytes());
//                 buf[33..37].copy_from_slice(&gyro[2].to_le_bytes());
//                 buf[37..41].copy_from_slice(&game_rotation[0].to_le_bytes());
//                 buf[41..45].copy_from_slice(&game_rotation[1].to_le_bytes());
//                 buf[45..49].copy_from_slice(&game_rotation[2].to_le_bytes());
//                 buf[49..53].copy_from_slice(&game_rotation[3].to_le_bytes());
//                 buf[53..57].copy_from_slice(&gravity[0].to_le_bytes());
//                 buf[57..61].copy_from_slice(&gravity[1].to_le_bytes());
//                 buf[61..65].copy_from_slice(&gravity[2].to_le_bytes());
//                 65
//             }
//             DataEntry::EndRecording => {
//                 buf[0] = END_HEADER;
//                 1
//             }
//         };
//         Ok(&buf[..len])
//     }
// }
