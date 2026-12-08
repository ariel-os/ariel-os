use embassy_embedded_hal::adapter::BlockingAsync;
use embassy_nrf::nvmc::Nvmc;

pub type Nvm = BlockingAsync<Nvmc<'static>>;
pub type NvmError = embassy_nrf::nvmc::Error;

pub fn init(peripherals: &mut crate::OptionalPeripherals) -> Nvm {
    let nvm = Nvmc::new(peripherals.NVMC.take().unwrap());
    BlockingAsync::new(nvm)
}
