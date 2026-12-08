#![allow(missing_docs)]
pub struct Nvm;
impl embedded_storage_async::nor_flash::NorFlash for Nvm {
    const ERASE_SIZE: usize = 42;
    const WRITE_SIZE: usize = 42;
    async fn write(
        &mut self,
        _: u32,
        _: &[u8],
    ) -> core::result::Result<(), <Self as embedded_storage_async::nor_flash::ErrorType>::Error>
    {
        todo!()
    }
    async fn erase(
        &mut self,
        _: u32,
        _: u32,
    ) -> core::result::Result<(), <Self as embedded_storage_async::nor_flash::ErrorType>::Error>
    {
        todo!()
    }
}
impl embedded_storage_async::nor_flash::ErrorType for Nvm {
    type Error = NvmError;
}
impl embedded_storage_async::nor_flash::MultiwriteNorFlash for Nvm {}
impl embedded_storage_async::nor_flash::ReadNorFlash for Nvm {
    const READ_SIZE: usize = 42;
    async fn read(
        &mut self,
        _: u32,
        _: &mut [u8],
    ) -> core::result::Result<(), <Self as embedded_storage_async::nor_flash::ErrorType>::Error>
    {
        todo!()
    }
    fn capacity(&self) -> usize {
        todo!()
    }
}
#[derive(Debug, PartialEq)]
pub struct NvmError;
impl embedded_storage_async::nor_flash::NorFlashError for NvmError {
    fn kind(&self) -> embedded_storage_async::nor_flash::NorFlashErrorKind {
        todo!()
    }
}

#[must_use]
pub fn init(_: &mut crate::hal::OptionalPeripherals) -> Nvm {
    Nvm {}
}
