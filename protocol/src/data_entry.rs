//! Functionality relating to generic entries on the SD card.

use postcard_bindgen::PostcardBindings;
use serde::{Deserialize, Serialize};

use crate::imu_frame::ImuFrame;

/// The maximum number of bytes that can be stored in a single
/// frame of data.
pub const MAX_FRAME_BYTES: usize = 512;

// pub struct UninitialisedError;

/// A generic entry of data on the SD card.
#[derive(Debug, defmt::Format, Serialize, Deserialize, PostcardBindings)]
pub enum DataEntry {
    /// An entry marking the start of a recording.
    StartRecording,
    /// An entry containing IMU data.
    ImuFrame(ImuFrame),
    /// An entry marking the end of a recording.
    EndRecording,
}

impl DataEntry {
    /// Does this entry mark the end of a recording?
    /// This is needed as these entries must be flushed
    /// to the SD immediately in case power is lost before
    /// the SD card block is written.
    pub fn is_end_header(&self) -> bool {
        match self {
            DataEntry::EndRecording => true,
            _ => false,
        }
    }
}
