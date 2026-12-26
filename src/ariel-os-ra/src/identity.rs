//! Device identity support for Renesas RA MCUs.

/// Device unique identifier for Renesas RA MCUs.
pub struct DeviceId([u8; 16]);

impl ariel_os_embassy_common::identity::DeviceId for DeviceId {
    type Bytes = [u8; 16];

    #[allow(
        refining_impl_trait_reachable,
        reason = "Making this fallible would be a breaking API change for Ariel OS."
    )]
    fn get() -> Result<Self, core::convert::Infallible> {
        #[cfg(all(context = "ra8p1", target_arch = "arm"))]
        {
            let mut bytes = [0u8; 16];
            for (i, chunk) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let word = ra_metapac::INFO.uidr(i).read();
                chunk.copy_from_slice(&word.to_le_bytes());
            }
            Ok(Self(bytes))
        }

        #[cfg(not(all(context = "ra8p1", target_arch = "arm")))]
        Ok(Self([0u8; 16]))
    }

    fn bytes(&self) -> Self::Bytes {
        self.0
    }
}
