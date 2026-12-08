//! Provides access to the non-volatile memory of the chip/board.

#![no_std]
#![deny(missing_docs)]

pub use ariel_os_hal::hal::nvm::{Nvm, NvmError};

use ariel_os_hal::hal::{OptionalPeripherals, nvm::init as nvm_init};
use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex,
    mutex::{Mutex, MutexGuard},
    once_lock::OnceLock,
};

static NVM_DRIVER: OnceLock<Mutex<CriticalSectionRawMutex, Nvm>> = OnceLock::new();

/// Initializes the non-volatile memory controller.
pub fn init(p: &mut OptionalPeripherals) {
    let nvm = nvm_init(p);
    let _ = NVM_DRIVER.init(Mutex::new(nvm));
}

/// Returns a [`MutexGuard`] of the global non-volatile memory controller.
///
/// Note: don't forget to drop the mutex guard returned by this to unlock access to the NVM.
pub async fn lock() -> MutexGuard<'static, CriticalSectionRawMutex, Nvm> {
    NVM_DRIVER.get().await.lock().await
}
