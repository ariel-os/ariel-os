#![allow(missing_docs)]

use ariel_os_device_update::{DeviceUpdater, DeviceUpdaterBuilder};
use ariel_os_embassy_common::bootloader::{BootLoaderBackend, BootLoaderStorage, FlashConfig};
use embedded_storage::nor_flash::{self, NorFlash, ReadNorFlash};

use crate::hal::OptionalPeripherals;

pub fn init(peripherals: &mut OptionalPeripherals) {}

pub struct HalBootLoaderBackend;

#[allow(unsafe_code)]
impl BootLoaderBackend for HalBootLoaderBackend {
    type ACTIVE = DummyFlash;
    type DFU = DummyFlash;
    type STATE = DummyFlash;

    fn storage_config<'a>() -> BootLoaderStorage<'a, Self::ACTIVE, Self::DFU, Self::STATE> {
        unimplemented!()
    }
    fn enable_watchdog() {
        unimplemented!()
    }
    fn pet_watchdog() {
        unimplemented!()
    }
}

// Dummy NorFlash implementation.

pub struct DummyFlash;
impl NorFlash for DummyFlash {
    const ERASE_SIZE: usize = 42;
    const WRITE_SIZE: usize = 42;
    fn erase(&mut self, from: u32, to: u32) -> Result<(), Self::Error> {
        unimplemented!()
    }
    fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), Self::Error> {
        unimplemented!()
    }
}

impl ReadNorFlash for DummyFlash {
    const READ_SIZE: usize = 42;
    fn capacity(&self) -> usize {
        unimplemented!()
    }
    fn read(&mut self, offset: u32, bytes: &mut [u8]) -> Result<(), Self::Error> {
        unimplemented!()
    }
}

impl nor_flash::ErrorType for DummyFlash {
    type Error = FlashError;
}

#[derive(Debug, PartialEq)]
pub struct FlashError;
impl nor_flash::NorFlashError for FlashError {
    fn kind(&self) -> nor_flash::NorFlashErrorKind {
        unimplemented!()
    }
}

#[derive(Debug)]
pub struct HalDeviceUpdaterError;
pub struct HalDeviceUpdaterBuilder;

impl HalDeviceUpdaterBuilder {
    pub fn new() -> Self {
        unimplemented!()
    }
}

impl DeviceUpdaterBuilder for HalDeviceUpdaterBuilder {
    fn updater(&mut self) -> HalDeviceUpdater {
        unimplemented!()
    }
}

pub struct HalDeviceUpdater;

impl DeviceUpdater for HalDeviceUpdater {
    const CHUNK_SIZE: usize = 4096;
    type InnerError = HalDeviceUpdaterError;
    async fn mark_booted(
        &mut self,
    ) -> Result<(), ariel_os_device_update::DeviceUpdaterError<Self::InnerError>> {
        unimplemented!()
    }
    async fn mark_ready_to_update(
        &mut self,
    ) -> Result<(), ariel_os_device_update::DeviceUpdaterError<Self::InnerError>> {
        unimplemented!()
    }
    async fn read_firmware(
        &mut self,
        offset: u32,
        buffer: &mut [u8],
    ) -> Result<(), ariel_os_device_update::DeviceUpdaterError<Self::InnerError>> {
        unimplemented!()
    }
    async fn write_firmware(
        &mut self,
        offset: u32,
        data: &[u8],
    ) -> Result<(), ariel_os_device_update::DeviceUpdaterError<Self::InnerError>> {
        unimplemented!()
    }
    async fn partition_capacity(&mut self) -> usize {
        unimplemented!()
    }
}
