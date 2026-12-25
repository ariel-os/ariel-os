use embassy_rp::{Peri, flash::Async, peripherals};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, mutex::MutexGuard};

use crate::dma::DmaIrqs;

pub type Nvm<'a> = embassy_rp::flash::Flash<'a, peripherals::FLASH, Async, FLASH_SIZE>;
pub type NvmError = embassy_rp::flash::Error;

pub struct NvmPeripheral<'a> {
    flash: Peri<'a, peripherals::FLASH>,
    dma: Peri<'a, peripherals::DMA_CH1>,
}

impl<'a> NvmPeripheral<'a> {
    // Only one mutable reference on `NvmPeripheral` can be held when reborrowing,
    // this function solves that.
    fn reborrow(&mut self) -> (Peri<'_, peripherals::FLASH>, Peri<'_, peripherals::DMA_CH1>) {
        (self.flash.reborrow(), self.dma.reborrow())
    }
}

const FLASH_SIZE: usize = ariel_os_utils::usize_from_env!("CHIP_NVM_SIZE_BYTES", "flash size");

/// Let ariel-os-nvm-driver take ownership of the NVM peripheral.
#[must_use]
pub fn take_peripherals(peripherals: &mut crate::OptionalPeripherals) -> NvmPeripheral<'static> {
    NvmPeripheral {
        flash: peripherals.FLASH.take().unwrap(),
        dma: peripherals.DMA_CH1.take().unwrap(),
    }
}
/// Initialize the NVM driver from the peripheral.
#[must_use]
pub fn init<'a>(
    nvm: &'a mut MutexGuard<'_, CriticalSectionRawMutex, NvmPeripheral<'static>>,
) -> Nvm<'a> {
    let (flash, dma) = nvm.reborrow();
    embassy_rp::flash::Flash::<_, Async, FLASH_SIZE>::new(flash, dma, DmaIrqs)
}
