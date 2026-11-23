#![no_std]

/// Error returned by [`DeviceUpdater`].
#[derive(Debug)]
pub enum DeviceUpdaterError<InnerError: core::fmt::Debug> {
    /// Operation was attempted while in a bad state.
    BadState,
    /// An error happened when interacting with the storage medium.
    Inner(InnerError),
}

/// Allows to obtain a configured [`DeviceUpdater`].
///
/// # For implementors
///
/// This is where you can initialize internal buffers that are usually passed by reference to
/// the firmware updater implementations.
pub trait DeviceUpdaterBuilder {
    /// Initialize the [`DeviceUpdater`] for this platform and return it.
    fn updater(&mut self) -> impl DeviceUpdater + '_;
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
