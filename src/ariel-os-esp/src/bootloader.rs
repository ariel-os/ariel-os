use crate::OptionalPeripherals;
use ariel_os_device_update::{DeviceUpdater, DeviceUpdaterError};
use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex,
    mutex::{Mutex, MutexGuard},
    once_lock::OnceLock,
};
use embedded_storage::nor_flash::{NorFlash, ReadNorFlash};
use esp_bootloader_esp_idf::{
    ota::OtaImageState, ota_updater::OtaUpdater, partitions::PARTITION_TABLE_MAX_LEN,
};
use esp_storage::FlashStorage;
use static_cell::{ConstStaticCell, StaticCell};

pub type HalDeviceUpdater<'a> = EspDeviceUpdater<'a>;

const WRITE_SIZE: usize = <FlashStorage<'_> as NorFlash>::WRITE_SIZE;

static FLASH_STORAGE: StaticCell<FlashStorage<'static>> = StaticCell::new();
static UPDATER_BUFFER: ConstStaticCell<[u8; PARTITION_TABLE_MAX_LEN]> =
    ConstStaticCell::new([0; PARTITION_TABLE_MAX_LEN]);

static UPDATER: OnceLock<Mutex<CriticalSectionRawMutex, EspDeviceUpdater<'static>>> =
    OnceLock::new();

/// Get access to the updater.
///
/// This function will wait until the lock on it is released.
pub async fn lock_updater<'a>() -> MutexGuard<'a, CriticalSectionRawMutex, EspDeviceUpdater<'static>>
{
    UPDATER.get().await.lock().await
}

// Initializes the NVMC needed for operating on the flash.
pub fn init(peripherals: &mut OptionalPeripherals) {
    let flash = peripherals.FLASH.take().unwrap();

    let storage_ref = FLASH_STORAGE.init(FlashStorage::new(flash));

    let updater = OtaUpdater::new(storage_ref, UPDATER_BUFFER.take()).unwrap();

    let _ = UPDATER.init(Mutex::new(EspDeviceUpdater { updater }));
}

pub struct EspDeviceUpdater<'a> {
    updater: OtaUpdater<'a, FlashStorage<'static>>,
}

impl<'a> DeviceUpdater for EspDeviceUpdater<'a> {
    type InnerError = esp_bootloader_esp_idf::partitions::Error;

    // Sometimes the minimum write size can be a bit small.
    const CHUNK_SIZE: usize = WRITE_SIZE * 4;

    async fn mark_booted(&mut self) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        self.updater
            .set_current_ota_state(OtaImageState::Valid)
            .map_err(DeviceUpdaterError::Inner)
    }

    async fn mark_ready_to_update(&mut self) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        // TODO: change error type to accommodate the errors from those functions ?
        self.updater
            .activate_next_partition()
            .map_err(DeviceUpdaterError::Inner)?;
        self.updater
            .set_current_ota_state(OtaImageState::New)
            .map_err(DeviceUpdaterError::Inner)
    }

    async fn read_firmware(
        &mut self,
        offset: u32,
        buffer: &mut [u8],
    ) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        let (mut partition, _t) = self
            .updater
            .next_partition()
            .map_err(DeviceUpdaterError::Inner)?;
        partition
            .read(offset, buffer)
            .map_err(DeviceUpdaterError::Inner)
    }
    async fn write_firmware(
        &mut self,
        offset: u32,
        data: &[u8],
    ) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        // Check if we correctly booted before starting an update.
        if self
            .updater
            .current_ota_state()
            .map_err(DeviceUpdaterError::Inner)?
            != OtaImageState::Valid
        {
            return Err(DeviceUpdaterError::BadState);
        }

        let (mut partition, _t) = self
            .updater
            .next_partition()
            .map_err(DeviceUpdaterError::Inner)?;
        partition
            .write(offset, data)
            .map_err(DeviceUpdaterError::Inner)
    }
    async fn partition_capacity(&mut self) -> Result<usize, DeviceUpdaterError<Self::InnerError>> {
        Ok(self
            .updater
            .next_partition()
            .map_err(DeviceUpdaterError::Inner)?
            .0
            .partition_size())
    }
}
