#![no_std]

use ariel_os_device_update::{DeviceUpdater, DeviceUpdaterError};
use ariel_os_embassy_common::bootloader::{BootLoaderBackend, FlashConfig};
use ariel_os_hal::hal::bootloader::HalBootLoaderBackend;
use ariel_os_rt::memory::sections;
use embassy_boot::{AlignedBuffer, BlockingFirmwareUpdater};
use embassy_embedded_hal::flash::partition::BlockingPartition;
use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex,
    mutex::{Mutex, MutexGuard},
    once_lock::OnceLock,
};
use embedded_storage::nor_flash::NorFlash;
use static_cell::ConstStaticCell;

pub type HalDeviceUpdater<'a> = EmbassyBootDeviceUpdater<'a>;

type DfuFlash = <HalBootLoaderBackend as BootLoaderBackend>::DFU;
type StateFlash = <HalBootLoaderBackend as BootLoaderBackend>::STATE;

const WRITE_SIZE: usize = <StateFlash as NorFlash>::WRITE_SIZE;
static UPDATER_BUFFER: ConstStaticCell<AlignedBuffer<WRITE_SIZE>> =
    ConstStaticCell::new(AlignedBuffer { 0: [0; WRITE_SIZE] });

static UPDATER: OnceLock<Mutex<CriticalSectionRawMutex, EmbassyBootDeviceUpdater<'static>>> =
    OnceLock::new();

/// Get access to the updater.
///
/// This function will wait until the lock on it is released.
pub async fn lock_updater<'a>()
-> MutexGuard<'a, CriticalSectionRawMutex, EmbassyBootDeviceUpdater<'static>> {
    UPDATER.get().await.lock().await
}

pub fn init() {
    let flash_config = flash_config();

    let config = HalBootLoaderBackend::config_firmware_updater(&flash_config).unwrap();

    let aligned = UPDATER_BUFFER.take();

    let updater = BlockingFirmwareUpdater::new(config, aligned.as_mut());

    let _ = UPDATER.init(Mutex::new(EmbassyBootDeviceUpdater { updater }));
}

pub const fn flash_config() -> FlashConfig {
    FlashConfig {
        active: sections::ACTIVE,
        dfu: sections::DFU,
        bootloader_state: sections::BOOTLOADER_STATE,
    }
}

pub struct EmbassyBootDeviceUpdater<'a> {
    updater: BlockingFirmwareUpdater<
        'a,
        BlockingPartition<'a, CriticalSectionRawMutex, DfuFlash>,
        BlockingPartition<'a, CriticalSectionRawMutex, StateFlash>,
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
