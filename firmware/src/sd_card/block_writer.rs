use defmt::info;
use embassy_stm32::sdmmc::sd::DataBlock;

pub struct BlockedWriter {
    buffer: [u8; 512],
    len: usize,
}

impl BlockedWriter {
    pub fn new() -> Self {
        Self {
            buffer: [0u8; 512],
            len: 0,
        }
    }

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

pub trait ToDataBlock {
    fn to_data_block(self) -> DataBlock;
}

impl ToDataBlock for &[u8] {
    fn to_data_block(self) -> DataBlock {
        let (chunks, _) = self.as_chunks::<4>();
        DataBlock(core::array::from_fn(|i| u32::from_le_bytes(chunks[i])))
    }
}
