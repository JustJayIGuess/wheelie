//! Implementation of a writer that takes in data of varying sizes and returns the data
//! in blocks of 512 bytes, to be written to the SD card.

use defmt::info;
use embassy_stm32::sdmmc::sd::DataBlock;

use crate::sd_card::SD_BLOCK_SIZE;

/// A blocked writer. This takes in data of varying sizes and returns it in blocks
/// of 512 bytes.
pub struct BlockedWriter {
    buffer: [u8; SD_BLOCK_SIZE],
    len: usize,
}

impl Default for BlockedWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockedWriter {
    /// Create a new blocked writer.
    pub fn new() -> Self {
        Self {
            buffer: [0u8; SD_BLOCK_SIZE],
            len: 0,
        }
    }

    /// Push the data in `data` to the writer until a 512-byte block is completed, then return
    /// [`Some`] with the 512-byte block contained. `data` is modified to refer to only the
    /// remaining data that has not yet been written. If the write does not complete a 512-byte
    /// block, [`None`] is returned.
    pub fn push(&mut self, data: &mut &[u8]) -> Option<&[u8]> {
        let split = data.len().min(self.buffer.len() - self.len);
        let (head, tail) = data.split_at(split);
        self.buffer[self.len..self.len + split].copy_from_slice(head);
        self.len += split;
        *data = tail;

        if self.len == self.buffer.len() {
            self.len = 0;
            Some(&self.buffer)
        } else {
            None
        }
    }

    /// Finish the current 512-byte block, filling the remainder of the block with zeroes.
    /// If no data has been pushed to the newest 512-byte block, [`None`] is returned,
    /// otherwise a reference to the filled block is returned inside [`Some`].
    pub fn finish(&mut self) -> Option<&[u8]> {
        info!("Finish request, len={}", &self.len);
        if self.len == 0 {
            return None;
        }
        self.buffer[self.len..].fill(0u8);
        self.len = 0;
        Some(&self.buffer)
    }
}

/// A trait indicating that the type can be converted into a [`DataBlock`].
pub trait ToDataBlock {
    /// Convert this object into a [`DataBlock`].
    fn to_data_block(self) -> DataBlock;
}

impl ToDataBlock for &[u8] {
    fn to_data_block(self) -> DataBlock {
        let (chunks, _) = self.as_chunks::<4>();
        DataBlock(core::array::from_fn(|i| u32::from_le_bytes(chunks[i])))
    }
}
