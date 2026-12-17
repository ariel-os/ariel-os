use core::marker::PhantomData;

use ariel_os_nvm_driver::Nvm;

use crate::{DeviceUpdater, DeviceUpdaterError};

#[derive(Debug)]
pub struct HalDeviceUpdaterError;
pub struct HalDeviceUpdaterBuilder<'a> {
    nvm: Nvm<'a>,
}

impl HalDeviceUpdaterBuilder {
    pub fn new(_nvm: Nvm<'a>) -> Self {
        unimplemented!()
    }
    pub fn updater(&'a mut self) -> HalDeviceUpdater<'a> {
        unimplemented!()
    }
}

pub struct HalDeviceUpdater<'a> {
    _p: PhantomData<&'a ()>,
}

impl DeviceUpdater for HalDeviceUpdater<'_> {
    const CHUNK_SIZE: usize = 256;
    type InnerError = HalDeviceUpdaterError;
    async fn mark_booted(&mut self) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        unimplemented!()
    }
    async fn mark_ready_to_update(&mut self) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        unimplemented!()
    }
    async fn read_firmware(
        &mut self,
        _offset: u32,
        _buffer: &mut [u8],
    ) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        unimplemented!()
    }
    async fn write_firmware(
        &mut self,
        _offset: u32,
        _data: &[u8],
    ) -> Result<(), DeviceUpdaterError<Self::InnerError>> {
        unimplemented!()
    }
    async fn partition_capacity(
        &mut self,
    ) -> Result<usize, DeviceUpdaterError<HalDeviceUpdaterError>> {
        unimplemented!()
    }
}
