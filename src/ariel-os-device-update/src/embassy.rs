use core::cell::RefCell;

use ariel_os_embassy_common::bootloader::{BootLoaderBackend, FlashConfig};
use ariel_os_hal::hal::{bootloader::HalBootLoaderBackend, nvm::Nvm};
use ariel_os_rt::memory::sections;
use embassy_boot::{AlignedBuffer, BlockingFirmwareUpdater};
use embassy_embedded_hal::flash::partition::BlockingPartition;
use embassy_sync::blocking_mutex::{self, raw::CriticalSectionRawMutex};
use embedded_storage::nor_flash::NorFlash;

use crate::{DeviceUpdater, DeviceUpdaterError};

fn flash_config() -> FlashConfig {
    FlashConfig {
        active: sections::ACTIVE,
        dfu: sections::DFU,
        bootloader_state: sections::BOOTLOADER_STATE,
    }
}

pub struct HalDeviceUpdaterBuilder<'a> {
    state_buffer: AlignedBuffer<WRITE_SIZE>,
    backend: HalBootLoaderBackend<'a>,
}

impl<'a> HalDeviceUpdaterBuilder<'a> {
    pub fn new(nvm: Nvm<'a>) -> Self {
        Self {
            state_buffer: AlignedBuffer { 0: [0; WRITE_SIZE] },
            backend: HalBootLoaderBackend::new(nvm),
        }
    }
    pub fn updater(&'a mut self) -> HalDeviceUpdater<'a> {
        let flash_config = flash_config();
        let config = self.backend.config_firmware_updater(&flash_config).unwrap();
        let updater = BlockingFirmwareUpdater::new(config, self.state_buffer.as_mut());
        EmbassyBootDeviceUpdater { updater }
    }
}

pub type HalDeviceUpdater<'a> = EmbassyBootDeviceUpdater<'a>;

type DfuFlash<'a> = <HalBootLoaderBackend<'a> as BootLoaderBackend>::DFU;
type StateFlash<'a> = <HalBootLoaderBackend<'a> as BootLoaderBackend>::STATE;

const WRITE_SIZE: usize = <StateFlash<'_> as NorFlash>::WRITE_SIZE;

pub struct EmbassyBootDeviceUpdater<'a> {
    updater: BlockingFirmwareUpdater<
        'a,
        BlockingPartition<'a, CriticalSectionRawMutex, DfuFlash<'a>>,
        BlockingPartition<'a, CriticalSectionRawMutex, StateFlash<'a>>,
    >,
}

impl<'a> DeviceUpdater for EmbassyBootDeviceUpdater<'a> {
    type InnerError = embassy_boot::FirmwareUpdaterError;

    // Sometimes the minimum write size can be a bit small.
    const CHUNK_SIZE: usize = WRITE_SIZE * 4;

    async fn write_firmware(
        &mut self,
        offset: u32,
        data: &[u8],
    ) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        self.updater
            .write_firmware(offset as usize, data)
            .map_err(|e| {
                if matches!(e, embassy_boot::FirmwareUpdaterError::BadState) {
                    DeviceUpdaterError::BadState
                } else {
                    DeviceUpdaterError::Inner(e)
                }
            })
    }
    async fn read_firmware(
        &mut self,
        offset: u32,
        buffer: &mut [u8],
    ) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        self.updater
            .read_dfu(offset, buffer)
            .map_err(DeviceUpdaterError::Inner)
    }

    async fn mark_ready_to_update(&mut self) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        self.updater
            .mark_updated()
            .map_err(DeviceUpdaterError::Inner)
    }

    async fn mark_booted(&mut self) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        self.updater
            .mark_booted()
            .map_err(DeviceUpdaterError::Inner)
    }

    async fn partition_capacity(&mut self) -> Result<usize, DeviceUpdaterError<Self::InnerError>> {
        Ok(flash_config().active.len())
    }
}
