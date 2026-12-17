use embassy_embedded_hal::adapter::BlockingAsync;
use embassy_nrf::{Peri, nvmc::Nvmc};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, mutex::MutexGuard};

pub type NvmPeripheral<'a> = Peri<'a, embassy_nrf::peripherals::NVMC>;
pub type Nvm<'a> = BlockingAsync<Nvmc<'a>>;
pub type NvmError = embassy_nrf::nvmc::Error;

/// Let ariel-os-nvm-driver take ownership of the NVM peripheral.
#[must_use]
pub fn take_peripherals(peripherals: &mut crate::OptionalPeripherals) -> NvmPeripheral<'static> {
    peripherals.NVMC.take().unwrap()
}

/// Initialize the NVM driver from the peripheral.
#[must_use]
pub fn init<'a>(
    nvm: &'a mut MutexGuard<'_, CriticalSectionRawMutex, NvmPeripheral<'static>>,
) -> Nvm<'a> {
    BlockingAsync::new(Nvmc::new(nvm.reborrow()))
}
