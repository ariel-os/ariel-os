// TODO: we may later want to introduce a Cargo feature for async flash drivers, possibly enabled
// by laze.

use embassy_stm32::{Peri, flash, peripherals};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, mutex::MutexGuard};

#[cfg(capability = "async-flash-driver")]
embassy_stm32::bind_interrupts!(struct Irqs {
    FLASH => flash::InterruptHandler;
});

pub type NvmPeripheral<'a> = Peri<'a, peripherals::FLASH>;

#[cfg(capability = "async-flash-driver")]
pub type Nvm<'a> = flash::Flash<'a>;
#[cfg(not(capability = "async-flash-driver"))]
pub type Nvm<'a> = embassy_embedded_hal::adapter::BlockingAsync<flash::Flash<'a, flash::Blocking>>;
pub type NvmError = flash::Error;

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
    #[cfg(capability = "async-flash-driver")]
    let flash = flash::Flash::new(nvm.reborrow(), Irqs);
    #[cfg(not(capability = "async-flash-driver"))]
    let flash = embassy_embedded_hal::adapter::BlockingAsync::new(flash::Flash::new_blocking(
        nvm.reborrow(),
    ));
    flash
}
