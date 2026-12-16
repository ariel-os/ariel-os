//!Bootloader backend
use core::cell::RefCell;

use ariel_os_embassy_common::bootloader::{BootLoaderBackend, BootLoaderStorage};
use embassy_sync::blocking_mutex::{Mutex, raw::CriticalSectionRawMutex};

use crate::nvm::Nvm;

// Duplicated from ariel-os-storage, may need to unify this somehow.
const FLASH_OFFSET: u32 =
    ariel_os_utils::u32_from_env!("CHIP_NVM_START_ADDRESS", "flash start address");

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
        BootLoaderStorage::new_same_flash(&self.nvm, FLASH_OFFSET)
    }

    fn enable_watchdog() {
        unimplemented!()
    }
    fn pet_watchdog() {
        unimplemented!()
    }
}
