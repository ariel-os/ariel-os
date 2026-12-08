//! Provides access to the non-volatile memory of the chip/board.
//!
//! This is an internal crate of Ariel OS.

#![no_std]
#![deny(missing_docs)]

pub use ariel_os_hal::hal::nvm::{Nvm, NvmError};

use ariel_os_hal::hal::{
    OptionalPeripherals,
    nvm::{NvmPeripheral, init as nvm_init, take_peripherals},
};
use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex, mutex::Mutex, once_lock::OnceLock,
};

static NVM_PERIPHERAL: OnceLock<Mutex<CriticalSectionRawMutex, NvmPeripheral<'static>>> =
    OnceLock::new();

/// Get ownership of the peripherals needed to access the NVM.
pub fn init(p: &mut OptionalPeripherals) {
    let nvm = take_peripherals(p);
    let _ = NVM_PERIPHERAL.init(Mutex::new(nvm));
}
/// Try to lock the NVM driver while executing the closure.
///
/// # Errors
/// If the NVM cannot be locked, it will return an error and not execute
/// the function given in parameter.
pub fn try_with_lock<T>(
    f: impl FnOnce(Nvm<'_>) -> T,
) -> Result<T, embassy_sync::mutex::TryLockError> {
    let mut guard = match NVM_PERIPHERAL.try_get() {
        Some(m) => m.try_lock()?,
        None => unreachable!("NVM_PERIPHERAL should be initialized at this point"),
    };
    let nvm = nvm_init(&mut guard);
    Ok(f(nvm))
}

/// Lock the NVM driver while executing the closure.
pub async fn with_lock<T>(f: impl AsyncFnOnce(Nvm<'_>) -> T) -> T {
    let mut guard = NVM_PERIPHERAL.get().await.lock().await;
    let nvm = nvm_init(&mut guard);
    // We need to await on the function here as otherwise we don't have the guarantee that the
    // lock will be held long enough on functions returning a future.
    f(nvm).await
}
