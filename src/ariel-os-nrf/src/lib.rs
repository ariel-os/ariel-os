//! Items specific to the Nordic Semiconductor nRF MCUs.

#![no_std]
#![cfg_attr(nightly, feature(doc_cfg))]
#![deny(missing_docs)]

pub mod gpio;

mod irqs;

#[doc(hidden)]
pub mod peripheral {
    pub use embassy_nrf::Peri;
}

#[cfg(feature = "ble")]
#[doc(hidden)]
pub mod ble;

#[cfg(feature = "bootloader")]
#[doc(hidden)]
pub mod bootloader;

#[cfg(feature = "external-interrupts")]
#[doc(hidden)]
pub mod extint_registry;

#[cfg(feature = "hwrng")]
#[doc(hidden)]
pub mod hwrng;

#[cfg(feature = "i2c")]
pub mod i2c;

#[doc(hidden)]
pub mod identity;

#[cfg(feature = "nrf91-modem")]
#[doc(hidden)]
pub mod modem;

#[cfg(feature = "ltem-nrf-modem")]
#[doc(hidden)]
pub mod ltem;

#[cfg(feature = "spi")]
pub mod spi;

#[cfg(feature = "uart")]
pub mod uart;

#[cfg(feature = "storage")]
#[doc(hidden)]
pub mod storage;

#[cfg(feature = "usb")]
#[doc(hidden)]
pub mod usb;

#[cfg(feature = "executor-interrupt")]
#[doc(hidden)]
pub use embassy_executor::InterruptExecutor as Executor;

#[cfg(feature = "executor-interrupt")]
#[cfg(context = "nrf51")]
ariel_os_embassy_common::executor_swi!(SWI0);

#[cfg(feature = "executor-interrupt")]
#[cfg(context = "nrf52")]
ariel_os_embassy_common::executor_swi!(EGU0_SWI0);

#[cfg(feature = "executor-interrupt")]
#[cfg(any(context = "nrf53", context = "nrf91"))]
ariel_os_embassy_common::executor_swi!(EGU0);

#[cfg(feature = "executor-interrupt")]
#[cfg(context = "nrf54l")]
ariel_os_embassy_common::executor_swi!(SWI00);

use embassy_nrf::{Peri, PeripheralType, config::Config};

#[doc(hidden)]
pub use embassy_nrf::{OptionalPeripherals, interrupt};

pub use embassy_nrf::peripherals;

#[cfg(feature = "executor-interrupt")]
#[doc(hidden)]
pub static EXECUTOR: Executor = Executor::new();

#[doc(hidden)]
pub trait IntoPeripheral<'a, T: PeripheralType>: private::Sealed {
    fn into_hal_peripheral(self) -> Peri<'a, T>;
}

impl<T: PeripheralType> private::Sealed for Peri<'_, T> {}

#[doc(hidden)]
impl<'a, T: PeripheralType> IntoPeripheral<'a, T> for Peri<'a, T> {
    fn into_hal_peripheral(self) -> Peri<'a, T> {
        self
    }
}

mod private {
    pub trait Sealed {}
}

#[doc(hidden)]
#[allow(unused_mut, reason = "conditional compilation")]
#[must_use]
pub fn init() -> OptionalPeripherals {
    enable_flash_cache();

    let mut config = Config::default();

    #[cfg(all(feature = "ble", context = "nrf54l"))]
    {
        // BLE needs the clock speed to be 128MHz, this is indicated in the Multiprotocol Service Layer integration notes
        // https://nrfconnectdocs.nordicsemi.com/ncs/3.4.0/nrfxlib/mpsl/doc/mpsl.html
        config.clock_speed = embassy_nrf::config::ClockSpeed::CK128;
    }

    let peripherals = embassy_nrf::init(config);
    OptionalPeripherals::from(peripherals)
}

fn enable_flash_cache() {
    // (no flash cache on nrf51)
    cfg_select! {
        any(context = "nrf52", context = "nrf5340-net", context = "nrf91") => {
            embassy_nrf::pac::NVMC
                .icachecnf()
                .write(|w| w.set_cacheen(true));
        }
        context = "nrf5340-app" => {
            embassy_nrf::pac::CACHE_S
                .enable()
                .write(|w| w.set_enable(true));
        }
        context = "nrf54l15-app" => {
            embassy_nrf::pac::ICACHE_S
                .enable()
                .write(|w| w.set_enable(true));
        }
        _ => {}
    }
}
