use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, mutex::MutexGuard};
use esp_hal::peripherals::FLASH;
use esp_storage::{FlashStorage, FlashStorageError};

pub type NvmPeripheral<'a> = FLASH<'a>;
pub type Nvm<'a> = FlashStorage<'a>;
pub type NvmError = FlashStorageError;

/// Let ariel-os-nvm-driver take ownership of the NVM peripheral.
#[must_use]
pub fn take_peripherals(peripherals: &mut crate::OptionalPeripherals) -> NvmPeripheral<'static> {
    peripherals.FLASH.take().unwrap()
}

/// Initialize the NVM driver from the peripheral.
#[must_use]
pub fn init<'a>(
    nvm: &'a mut MutexGuard<'_, CriticalSectionRawMutex, NvmPeripheral<'static>>,
) -> Nvm<'a> {
    FlashStorage::new(nvm.reborrow())
}
