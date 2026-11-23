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

use ariel_os::{
    hal::bootloader::HalBootLoaderBackend,
    rt::{jump_to_application, memory::sections},
};
use ariel_os_embassy_common::bootloader::{BootLoaderBackend, FlashConfig};
use embassy_boot::{AlignedBuffer, State};

#[ariel_os::spawner(autostart)]
#[allow(clippy::missing_panics_doc)]
fn main(_spawner: ariel_os::asynch::Spawner) {
    let flash_config = FlashConfig {
        active: sections::ACTIVE,
        dfu: sections::DFU,
        bootloader_state: sections::BOOTLOADER_STATE,
    };

    let config = HalBootLoaderBackend::config(&flash_config).expect("valid bootloader config");

    // TODO: set up watchdog

    let mut aligned_buf =
        AlignedBuffer([0; <HalBootLoaderBackend as BootLoaderBackend>::SWAPPING_BUFFER_SIZE]);
    let mut bootloader = embassy_boot::BootLoader::new(config);
    let state = bootloader.prepare_boot(aligned_buf.as_mut()).unwrap();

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
