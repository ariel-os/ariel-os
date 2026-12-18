#![no_std]

cfg_select! {
    context = "esp" => {
        mod esp;
        use esp as backend;
    },
    any(context = "stm32", context = "nrf", context = "rp") => {
        mod embassy;
        use embassy as backend;
    }
    not(context = "ariel-os") => {
        mod dummy;
        use dummy as backend;
    }
    _ => {
        compile_error!("Unsupported platform");
    }
}

pub use backend::HalDeviceUpdater;

use backend::HalDeviceUpdaterBuilder;

/// Error returned by [`DeviceUpdater`].
#[derive(Debug)]
pub enum DeviceUpdaterError<InnerError: core::fmt::Debug> {
    /// Operation was attempted while in a bad state.
    BadState,
    /// An error happened when interacting with the storage medium.
    Inner(InnerError),
}

/// Trait used to interact with firmware updater for this device.
#[allow(async_fn_in_trait)]
pub trait DeviceUpdater {
    type InnerError: core::fmt::Debug;
    const CHUNK_SIZE: usize;
    /// Write to the update storage area.
    /// `offset` is the relative offset from the start of the inactive firmware partition
    /// to write to.
    ///
    /// # Errors
    ///
    /// This function returns an error when the bootloader is in a bad state
    /// (current firmware didnt call [`Self::mark_booted()`]) or a write error happened
    /// (unaligned or out of bounds).
    async fn write_firmware(
        &mut self,
        offset: u32,
        data: &[u8],
    ) -> Result<(), DeviceUpdaterError<Self::InnerError>>;

    /// Read from the update storage area.
    /// `offset` is the relative offset from the start of the inactive firmware partition
    /// to read from.
    ///
    /// # Errors
    ///
    /// This function returns an error when failing to read from the storage.
    async fn read_firmware(
        &mut self,
        offset: u32,
        buffer: &mut [u8],
    ) -> Result<(), DeviceUpdaterError<Self::InnerError>>;

    /// Mark current firmware as successfully booted.
    /// Preventing the bootloader from rolling back the update.
    async fn mark_booted(&mut self) -> Result<(), DeviceUpdaterError<Self::InnerError>>;
    /// Indicate that the new firmware has been written to the update slot, it will applied next boot.
    async fn mark_ready_to_update(&mut self) -> Result<(), DeviceUpdaterError<Self::InnerError>>;

    /// Returns the maximum size the firmware can be to fit in the partition, in bytes.
    async fn partition_capacity(&mut self) -> Result<usize, DeviceUpdaterError<Self::InnerError>>;
}

pub async fn with_updater_lock<T>(f: impl AsyncFnOnce(HalDeviceUpdater<'_>) -> T) -> T {
    ariel_os_nvm_driver::with_lock(async |nvm| {
        let mut builder = HalDeviceUpdaterBuilder::new(nvm);
        let device_updater = builder.updater();
        f(device_updater).await
    })
    .await
}
