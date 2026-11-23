use crate::{DeviceUpdater, DeviceUpdaterError};
use ariel_os_hal::hal::nvm::Nvm;
use embedded_storage::nor_flash::{NorFlash, ReadNorFlash};
use esp_bootloader_esp_idf::{
    ota::OtaImageState, ota_updater::OtaUpdater, partitions::PARTITION_TABLE_MAX_LEN,
};
use esp_storage::FlashStorage;

pub type HalDeviceUpdater<'a> = EspDeviceUpdater<'a>;

const WRITE_SIZE: usize = <FlashStorage<'_> as NorFlash>::WRITE_SIZE;

pub struct HalDeviceUpdaterBuilder<'a> {
    aligned: [u8; PARTITION_TABLE_MAX_LEN],
    nvm: Nvm<'a>,
}

impl<'a> HalDeviceUpdaterBuilder<'a> {
    pub fn new(nvm: Nvm<'a>) -> Self {
        Self {
            aligned: [0; PARTITION_TABLE_MAX_LEN],
            nvm,
        }
    }
    pub fn updater(&'a mut self) -> EspDeviceUpdater<'a> {
        let updater = OtaUpdater::new(&mut self.nvm, &mut self.aligned).unwrap();

        EspDeviceUpdater::new(updater)
    }
}

pub struct EspDeviceUpdater<'a> {
    updater: OtaUpdater<'a, FlashStorage<'a>>,
}

impl<'a> EspDeviceUpdater<'a> {
    pub fn new(updater: OtaUpdater<'a, FlashStorage<'a>>) -> Self {
        Self { updater }
    }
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
