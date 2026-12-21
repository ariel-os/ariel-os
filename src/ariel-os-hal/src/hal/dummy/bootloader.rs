#![allow(missing_docs)]

use core::cell::RefCell;

use ariel_os_embassy_common::bootloader::{BootLoaderBackend, BootLoaderStorage, FlashConfig};
use embassy_sync::blocking_mutex::{Mutex, raw::CriticalSectionRawMutex};
use embedded_storage::nor_flash::{self, NorFlash, ReadNorFlash};

use crate::hal::nvm::Nvm;

pub struct HalBootLoaderBackend<'n> {
    nvm: Mutex<CriticalSectionRawMutex, RefCell<Nvm<'n>>>,
}

impl<'n> HalBootLoaderBackend<'n> {
    #[must_use]
    pub fn new(nvm: Nvm<'n>) -> Self {
        Self {
            nvm: Mutex::new(RefCell::new(nvm)),
        }
    }
}

#[allow(unsafe_code)]
impl<'n> BootLoaderBackend for HalBootLoaderBackend<'n> {
    type ACTIVE = Nvm<'n>;
    type DFU = Nvm<'n>;
    type STATE = Nvm<'n>;

    fn storage_config(&self) -> BootLoaderStorage<'_, Self::ACTIVE, Self::DFU, Self::STATE> {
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
