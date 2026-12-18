#![allow(missing_docs)]

use core::marker::PhantomData;

use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, mutex::MutexGuard};

pub struct Nvm<'a> {
    _p: PhantomData<&'a ()>,
}

impl embedded_storage_async::nor_flash::NorFlash for Nvm<'_> {
    const ERASE_SIZE: usize = 42;
    const WRITE_SIZE: usize = 42;
    async fn write(
        &mut self,
        _: u32,
        _: &[u8],
    ) -> core::result::Result<(), <Self as embedded_storage_async::nor_flash::ErrorType>::Error>
    {
        todo!()
    }
    async fn erase(
        &mut self,
        _: u32,
        _: u32,
    ) -> core::result::Result<(), <Self as embedded_storage_async::nor_flash::ErrorType>::Error>
    {
        todo!()
    }
}
impl embedded_storage_async::nor_flash::ErrorType for Nvm<'_> {
    type Error = NvmError;
}
impl embedded_storage_async::nor_flash::MultiwriteNorFlash for Nvm<'_> {}
impl embedded_storage_async::nor_flash::ReadNorFlash for Nvm<'_> {
    const READ_SIZE: usize = 42;
    async fn read(
        &mut self,
        _: u32,
        _: &mut [u8],
    ) -> core::result::Result<(), <Self as embedded_storage_async::nor_flash::ErrorType>::Error>
    {
        todo!()
    }
    fn capacity(&self) -> usize {
        todo!()
    }
}

impl embedded_storage::nor_flash::NorFlash for Nvm<'_> {
    const ERASE_SIZE: usize = 42;
    const WRITE_SIZE: usize = 42;
    fn erase(&mut self, from: u32, to: u32) -> Result<(), Self::Error> {
        unimplemented!()
    }
    fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), Self::Error> {
        unimplemented!()
    }
}

impl embedded_storage::nor_flash::ReadNorFlash for Nvm<'_> {
    const READ_SIZE: usize = 42;
    fn capacity(&self) -> usize {
        unimplemented!()
    }
    fn read(&mut self, offset: u32, bytes: &mut [u8]) -> Result<(), Self::Error> {
        unimplemented!()
    }
}

#[derive(Debug, PartialEq)]
pub struct NvmError;
impl embedded_storage::nor_flash::NorFlashError for NvmError {
    fn kind(&self) -> embedded_storage_async::nor_flash::NorFlashErrorKind {
        todo!()
    }
}

pub struct NvmPeripheral<'a> {
    _p: PhantomData<&'a ()>,
}

/// Let ariel-os-nvm-driver take ownership of the NVM peripheral.
#[must_use]
pub fn take_peripherals(
    peripherals: &mut crate::hal::OptionalPeripherals,
) -> NvmPeripheral<'static> {
    unimplemented!()
}

/// Initialize the NVM driver from the peripheral.
#[must_use]
pub fn init<'a>(
    nvm: &'a mut MutexGuard<'_, CriticalSectionRawMutex, NvmPeripheral<'static>>,
) -> Nvm<'a> {
    unimplemented!()
}
