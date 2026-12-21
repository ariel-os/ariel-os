//! # ariel-os-bootloader
//!
//! Ariel OS bootloader, based on [embassy-boot](https://docs.rs/embassy-boot/0.7.0/embassy_boot/).
//!
//! ## Bootloader state
//!
//! Bootloader state is read from the first byte (offset 0) of the `BOOTLOADER_STATE` section.
//!
//! Values are (from [embassy-boot](https://github.com/embassy-rs/embassy/blob/4c9a8998805b95d472b5e8137b16588369c2a8b6/embassy-boot/src/lib.rs#L33)):
//!
//! - `REVERT_MAGIC = 0xC0`: Firmware has been reverted because `BOOT_MAGIC` wasn't written by the app
//!   since last boot.
//! - `BOOT_MAGIC = 0xD0`: Written by the application to indicate that it successfully booted.
//! - `SWAP_MAGIC = 0xF0`: Written by the application to ask the bootloader to swap the active partition
//!   with the dfu partition (applies the update).
//! - `DFU_DETACH_MAGIC = 0xE0`: Written by the application to ask the bootloader to enter USB DFU mode
//!   This is currently not implemented in `ariel-os-bootloader`.
#![no_main]
#![no_std]

use embassy_boot::{AlignedBuffer, State};
use embassy_sync::mutex::TryLockError;

use ariel_os::{
    hal::bootloader::HalBootLoaderBackend,
    rt::{jump_to_application, memory::sections},
};
use ariel_os_embassy_common::bootloader::{BootLoaderBackend, FlashConfig};

/// Executes the provided function with an exclusive lock on the bootloader resources.
///
/// This shares a lock with the storage component of Ariel OS.
///
/// # Errors
/// If the NVM cannot be locked, it will return an error and not execute
/// the function given in parameter.
fn try_with_bootloader_lock<T>(
    f: impl FnOnce(HalBootLoaderBackend<'_>) -> T,
) -> Result<T, TryLockError> {
    ariel_os_nvm_driver::try_with_lock(|nvm| {
        let backend = HalBootLoaderBackend::new(nvm);
        f(backend)
    })
}

fn flash_config() -> FlashConfig {
    FlashConfig {
        active: sections::ACTIVE,
        dfu: sections::DFU,
        bootloader_state: sections::BOOTLOADER_STATE,
    }
}

#[ariel_os::spawner(autostart)]
#[allow(clippy::missing_panics_doc)]
fn main(_spawner: ariel_os::asynch::Spawner) {
    let flash_config = flash_config();
    let state = try_with_bootloader_lock(|bootloader_backend| {
        let config = bootloader_backend
            .bootloader_config(&flash_config)
            .expect("valid bootloader config");

        // TODO: set up watchdog

        let mut aligned_buf = AlignedBuffer(
            [0; <HalBootLoaderBackend<'_> as BootLoaderBackend>::SWAPPING_BUFFER_SIZE],
        );
        let mut bootloader = embassy_boot::BootLoader::new(config);
        bootloader.prepare_boot(aligned_buf.as_mut()).unwrap()
    })
    .expect("storage should not be used by other components");

    if matches!(state, State::DfuDetach) {
        todo!("Implement our DFU mode");
    }
    jump_to_application(flash_config.active.start)
}

// For clippy.
#[cfg(not(context = "ariel-os"))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
