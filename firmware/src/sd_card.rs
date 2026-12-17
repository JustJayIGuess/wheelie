mod block_writer;

use defmt::{unwrap, warn};
use embassy_stm32::{
    Peri,
    peripherals::{DMA2_CH6, PA6, PA8, PA9, PB4, PB5, PB15, SDIO},
    sdmmc::{
        Sdmmc,
        sd::{self, Card, CmdBlock, StorageDevice},
    },
    time::Hertz,
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel, watch::Watch};
use postcard::to_slice;
use protocol::data_entry::{DataEntry, MAX_FRAME_BYTES};
use static_cell::StaticCell;

use crate::{
    irqs::Irqs,
    sd_card::block_writer::{BlockedWriter, ToDataBlock},
};

#[derive(Debug, Clone, Copy)]
pub enum SDState {
    Idle,
    Recording,
}

pub static SD_CHANNEL: Channel<CriticalSectionRawMutex, DataEntry, 64> = Channel::new();

/// Onus of management falls on the sources - this is not used in this file.
pub static SD_STATE: Watch<CriticalSectionRawMutex, SDState, 8> = Watch::new_with(SDState::Idle);

pub const SD_BLOCK_SIZE: u32 = 512;
static SDMMC: StaticCell<Sdmmc> = StaticCell::new();
static CMD_BLOCK: StaticCell<CmdBlock> = StaticCell::new();

pub async fn setup_sd(
    sdmmc: Peri<'static, SDIO>,
    dma: Peri<'static, DMA2_CH6>,
    clk: Peri<'static, PB15>,
    cmd: Peri<'static, PA6>,
    d0: Peri<'static, PB4>,
    d1: Peri<'static, PA8>,
    d2: Peri<'static, PA9>,
    d3: Peri<'static, PB5>,
) -> Option<StorageDevice<'static, 'static, Card>> {
    let sdmmc = SDMMC.init_with(|| {
        Sdmmc::new_4bit(
            sdmmc,
            dma,
            Irqs,
            clk,
            cmd,
            d0,
            d1,
            d2,
            d3,
            Default::default(),
        )
    });
    let cmd_block = CMD_BLOCK.init_with(CmdBlock::new);
    sd::StorageDevice::new_sd_card(sdmmc, cmd_block, Hertz(34_133_333 / 2))
        .await
        .ok()
}

#[embassy_executor::task]
pub async fn sd_task(mut sd: StorageDevice<'static, 'static, Card>) {
    let mut buf = [0u8; MAX_FRAME_BYTES];
    let sd_channel = SD_CHANNEL.receiver();
    let mut data_writer = BlockedWriter::new();

    let mut block_idx: u32 = 0;
    loop {
        let entry = sd_channel.receive().await;
        let mut data: &[u8] = unwrap!(to_slice(&entry, &mut buf).ok());
        while let Some(block) = data_writer.push(&mut data) {
            if let Err(e) = sd.write_block(block_idx, &block.to_data_block()).await {
                warn!("Failed to write SD block {}: {}", block_idx, e);
            } else {
                block_idx += 1;
            }
        }
        if entry.is_end_header() {
            if let Some(block) = data_writer.finish() {
                if let Err(e) = sd.write_block(block_idx, &block.to_data_block()).await {
                    warn!("Failed to write SD block {}: {}", block_idx, e);
                } else {
                    block_idx += 1;
                }
            }
        }
    }
}

/// Just consume channel values as there is no SD card.
#[embassy_executor::task]
pub async fn sd_dummy_task() {
    let sd_channel = SD_CHANNEL.receiver();
    loop {
        let _ = sd_channel.receive().await;
    }
}
