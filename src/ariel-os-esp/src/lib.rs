//! Items specific to the Espressif ESP MCUs.

#![no_std]
#![cfg_attr(nightly, feature(doc_cfg))]
#![deny(missing_docs)]

#[cfg(feature = "_radio-esp")]
extern crate alloc;

#[cfg(not(feature = "custom-app-descriptor"))]
mod app_desc {
    esp_bootloader_esp_idf::esp_app_desc!();
}

#[cfg(feature = "_radio-esp")]
mod radio;
#[cfg(feature = "_radio-esp")]
mod scheduler;
#[cfg(feature = "_radio-esp")]
mod semaphore;
#[cfg(feature = "_radio-esp")]
mod wait_queue;

pub mod gpio;

#[cfg(feature = "ble-esp")]
#[doc(hidden)]
pub mod ble;

#[cfg(feature = "hwrng")]
#[doc(hidden)]
pub mod hwrng {
    pub fn construct_rng(_peripherals: &mut crate::OptionalPeripherals) {
        // handled in `init()`
    }
}

#[cfg(feature = "i2c")]
pub mod i2c;

#[doc(hidden)]
pub mod identity;

#[cfg(feature = "spi")]
pub mod spi;

#[cfg(feature = "uart")]
pub mod uart;

#[cfg(feature = "usb")]
#[doc(hidden)]
pub mod usb;

#[cfg(feature = "wifi")]
#[doc(hidden)]
pub mod wifi;

#[doc(hidden)]
pub mod peripheral {}

pub mod peripherals {
    //! Types for the peripheral singletons.

    pub use esp_hal::peripherals::*;
}

#[cfg(feature = "time")]
mod time_driver;

#[doc(hidden)]
pub use esp_hal::peripherals::OptionalPeripherals;

#[doc(hidden)]
pub trait IntoPeripheral<'a, T> {
    fn into_hal_peripheral(self) -> T;
}

#[doc(hidden)]
impl<T> IntoPeripheral<'_, T> for T {
    fn into_hal_peripheral(self) -> T {
        self
    }
}

/// Initializes esp-hal before threading starts.
///
/// On chips that switch tasks through IPC, esp-hal only installs the IPC interrupt in
/// `esp_hal::init()`, so the first context switch needs it.
#[linkme::distributed_slice(ariel_os_rt::INIT_FUNCS)]
fn early_init() {
    let config = esp_hal::Config::default().with_cpu_clock(esp_hal::clock::CpuClock::max());

    #[allow(unused_variables, reason = "only needed for some features")]
    let peripherals = esp_hal::init(config);

    #[cfg(feature = "hwrng")]
    {
        ariel_os_log::debug!("initializing hwrng");
        let mut rng = esp_hal::rng::Rng::new();
        ariel_os_random::construct_rng(&mut ariel_os_random::RngAdapter(&mut rng));
    }

    #[cfg(feature = "time")]
    {
        let embassy_timer = {
            cfg_select! {
                context = "esp32" => {
                    use esp_hal::timer::timg::TimerGroup;
                    TimerGroup::new(peripherals.TIMG1).timer0
                }
                _ => {
                    use esp_hal::timer::systimer::SystemTimer;
                    SystemTimer::new(peripherals.SYSTIMER).alarm0
                }
            }
        };

        crate::time_driver::init(embassy_timer);
    }
}

#[doc(hidden)]
#[must_use]
#[expect(unsafe_code)]
pub fn init() -> OptionalPeripherals {
    // SAFETY: `early_init()` has dropped its instances, except the ones taken out below, and
    // this function is called only once.
    #[allow(unused_mut, reason = "mut only needed for some features")]
    let mut peripherals =
        OptionalPeripherals::from(unsafe { esp_hal::peripherals::Peripherals::steal() });

    #[cfg(feature = "time")]
    {
        cfg_select! {
            context = "esp32" => {
                peripherals.TIMG1.take();
            }
            _ => {
                peripherals.SYSTIMER.take();
            }
        }
    }

    peripherals
}

#[cfg(feature = "time")]
embassy_time_driver::time_driver_impl!(static TIMER_QUEUE: crate::time_driver::TimerQueue = crate::time_driver::TimerQueue::new());
