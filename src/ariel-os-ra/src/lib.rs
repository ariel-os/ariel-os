//! Items specific to Renesas RA MCUs.

#![no_std]
#![cfg_attr(nightly, feature(doc_cfg))]
#![deny(missing_docs)]

pub mod gpio;
#[doc(hidden)]
pub mod identity;

#[cfg(feature = "hwrng")]
#[doc(hidden)]
pub mod hwrng;
#[cfg(feature = "time")]
mod time;

use core::sync::atomic::{AtomicBool, Ordering};

use embassy_hal_internal::{Peri, PeripheralType};

static TAKEN: AtomicBool = AtomicBool::new(false);

#[doc(hidden)]
pub mod peripheral {
    pub use embassy_hal_internal::Peri;
}

/// Peripheral-to-HAL-peripheral conversion trait.
#[doc(hidden)]
pub trait IntoPeripheral<'a, T: PeripheralType>: private::Sealed {
    /// Converts into an owned [`Peri`].
    fn into_hal_peripheral(self) -> Peri<'a, T>;
}

impl<T: PeripheralType> private::Sealed for Peri<'_, T> {}

#[doc(hidden)]
impl<'a, T: PeripheralType> IntoPeripheral<'a, T> for Peri<'a, T> {
    fn into_hal_peripheral(self) -> Peri<'a, T> {
        self
    }
}

pub(crate) mod private {
    pub trait Sealed {}
}

macro_rules! define_ra_pins {
    ($(($name:ident, $port:expr, $pin:expr, $irq:expr)),* $(,)?) => {
        /// Peripheral singletons for Renesas RA MCUs.
        #[allow(
            non_camel_case_types,
            reason = "Pin names follow Renesas hardware naming (e.g., P0_00)."
        )]
        pub mod peripherals {
            use embassy_hal_internal::PeripheralType;

            use crate::gpio::{AnyPin, Pin};

            $(
                /// GPIO pin peripheral.
                #[derive(Copy, Clone)]
                pub struct $name;

                impl crate::private::Sealed for $name {}

                impl PeripheralType for $name {}

                impl From<$name> for AnyPin {
                    fn from(_: $name) -> Self {
                        Self::new($port, $pin)
                    }
                }

                impl Pin for $name {
                    const PORT: u8 = $port;
                    const PIN: u8 = $pin;
                    const IRQ_CHANNEL: Option<u8> = $irq;
                }
            )*
        }

        /// Available peripherals returned by [`init()`].
        #[allow(
            non_snake_case,
            missing_docs,
            reason = "Field names follow Renesas hardware naming and the struct is doc-hidden."
        )]
        #[doc(hidden)]
        pub struct OptionalPeripherals {
            $(
                pub $name: Option<Peri<'static, peripherals::$name>>,
            )*
        }

        impl OptionalPeripherals {
            #[expect(unsafe_code)]
            fn take() -> Self {
                assert!(!TAKEN.swap(true, Ordering::AcqRel), "peripherals already taken");
                Self {
                    $(
                        // SAFETY: `TAKEN` ensures peripheral singletons are created only once.
                        $name: Some(unsafe { Peri::new_unchecked(peripherals::$name) }),
                    )*
                }
            }
        }
    };
}

define_ra_pins!(
    (P0_00, 0, 0, Some(6)),
    (P0_01, 0, 1, Some(7)),
    (P0_02, 0, 2, Some(8)),
    (P0_03, 0, 3, Some(29)),
    (P0_04, 0, 4, Some(9)),
    (P0_05, 0, 5, Some(10)),
    (P0_06, 0, 6, Some(11)),
    (P0_07, 0, 7, Some(28)),
    (P0_08, 0, 8, Some(12)),
    (P0_09, 0, 9, Some(13)),
    (P0_10, 0, 10, Some(14)),
    (P0_11, 0, 11, Some(16)),
    (P0_12, 0, 12, Some(15)),
    (P0_13, 0, 13, Some(14)),
    (P0_14, 0, 14, Some(27)),
    (P0_15, 0, 15, Some(13)),
    (P1_00, 1, 0, Some(2)),
    (P1_01, 1, 1, Some(1)),
    (P1_02, 1, 2, Some(17)),
    (P1_03, 1, 3, Some(16)),
    (P1_04, 1, 4, Some(1)),
    (P1_05, 1, 5, Some(0)),
    (P1_06, 1, 6, Some(16)),
    (P1_07, 1, 7, Some(31)),
    (P1_08, 1, 8, Some(24)),
    (P1_09, 1, 9, Some(23)),
    (P1_10, 1, 10, Some(20)),
    (P1_11, 1, 11, Some(19)),
    (P1_12, 1, 12, Some(27)),
    (P1_13, 1, 13, Some(28)),
    (P1_14, 1, 14, Some(30)),
    (P1_15, 1, 15, Some(31)),
    (P2_00, 2, 0, None),
    (P2_01, 2, 1, Some(4)),
    (P2_02, 2, 2, Some(3)),
    (P2_03, 2, 3, Some(2)),
    (P2_04, 2, 4, Some(26)),
    (P2_05, 2, 5, Some(1)),
    (P2_06, 2, 6, Some(0)),
    (P2_07, 2, 7, Some(25)),
    (P2_08, 2, 8, Some(3)),
    (P2_09, 2, 9, Some(25)),
    (P2_10, 2, 10, Some(24)),
    (P2_11, 2, 11, Some(23)),
    (P2_12, 2, 12, Some(3)),
    (P2_13, 2, 13, Some(2)),
    (P2_14, 2, 14, Some(21)),
    (P2_15, 2, 15, Some(20)),
    (P3_00, 3, 0, Some(4)),
    (P3_01, 3, 1, Some(6)),
    (P3_02, 3, 2, Some(5)),
    (P3_03, 3, 3, Some(29)),
    (P3_04, 3, 4, Some(9)),
    (P3_05, 3, 5, Some(8)),
    (P3_06, 3, 6, Some(28)),
    (P3_07, 3, 7, Some(27)),
    (P3_08, 3, 8, Some(26)),
    (P3_09, 3, 9, Some(25)),
    (P3_10, 3, 10, Some(24)),
    (P3_11, 3, 11, Some(23)),
    (P3_12, 3, 12, Some(22)),
    (P3_13, 3, 13, Some(27)),
    (P3_14, 3, 14, Some(28)),
    (P3_15, 3, 15, Some(29)),
    (P4_00, 4, 0, Some(0)),
    (P4_01, 4, 1, Some(5)),
    (P4_02, 4, 2, Some(4)),
    (P4_03, 4, 3, Some(14)),
    (P4_04, 4, 4, Some(15)),
    (P4_05, 4, 5, Some(30)),
    (P4_06, 4, 6, Some(31)),
    (P4_07, 4, 7, Some(22)),
    (P4_08, 4, 8, Some(7)),
    (P4_09, 4, 9, Some(6)),
    (P4_10, 4, 10, Some(5)),
    (P4_11, 4, 11, Some(4)),
    (P4_12, 4, 12, Some(20)),
    (P4_13, 4, 13, Some(18)),
    (P4_14, 4, 14, Some(9)),
    (P4_15, 4, 15, Some(8)),
    (P5_00, 5, 0, Some(24)),
    (P5_01, 5, 1, Some(25)),
    (P5_02, 5, 2, Some(26)),
    (P5_03, 5, 3, Some(6)),
    (P5_04, 5, 4, Some(7)),
    (P5_05, 5, 5, Some(8)),
    (P5_06, 5, 6, Some(9)),
    (P5_07, 5, 7, Some(10)),
    (P5_08, 5, 8, Some(1)),
    (P5_09, 5, 9, Some(2)),
    (P5_10, 5, 10, Some(3)),
    (P5_11, 5, 11, Some(15)),
    (P5_12, 5, 12, Some(14)),
    (P5_13, 5, 13, Some(31)),
    (P5_14, 5, 14, Some(13)),
    (P5_15, 5, 15, Some(12)),
    (P6_00, 6, 0, Some(30)),
    (P6_01, 6, 1, Some(29)),
    (P6_02, 6, 2, Some(28)),
    (P6_03, 6, 3, Some(27)),
    (P6_04, 6, 4, Some(26)),
    (P6_05, 6, 5, Some(25)),
    (P6_06, 6, 6, Some(24)),
    (P6_07, 6, 7, Some(23)),
    (P6_08, 6, 8, Some(22)),
    (P6_09, 6, 9, Some(29)),
    (P6_10, 6, 10, Some(16)),
    (P6_11, 6, 11, Some(17)),
    (P6_12, 6, 12, Some(18)),
    (P6_13, 6, 13, Some(19)),
    (P6_14, 6, 14, Some(20)),
    (P6_15, 6, 15, Some(7)),
    (P7_00, 7, 0, Some(16)),
    (P7_01, 7, 1, Some(17)),
    (P7_02, 7, 2, Some(18)),
    (P7_03, 7, 3, Some(19)),
    (P7_04, 7, 4, Some(26)),
    (P7_05, 7, 5, Some(19)),
    (P7_06, 7, 6, Some(7)),
    (P7_07, 7, 7, Some(8)),
    (P7_08, 7, 8, Some(11)),
    (P7_09, 7, 9, Some(10)),
    (P7_10, 7, 10, Some(17)),
    (P7_11, 7, 11, Some(3)),
    (P7_12, 7, 12, Some(2)),
    (P7_13, 7, 13, Some(14)),
    (P7_14, 7, 14, Some(13)),
    (P7_15, 7, 15, Some(12)),
    (P8_00, 8, 0, Some(11)),
    (P8_01, 8, 1, Some(12)),
    (P8_02, 8, 2, Some(18)),
    (P8_03, 8, 3, Some(19)),
    (P8_04, 8, 4, Some(14)),
    (P8_05, 8, 5, Some(30)),
    (P8_06, 8, 6, Some(0)),
    (P8_07, 8, 7, Some(11)),
    (P8_08, 8, 8, Some(15)),
    (P8_09, 8, 9, Some(20)),
    (P8_10, 8, 10, Some(21)),
    (P8_11, 8, 11, Some(22)),
    (P8_12, 8, 12, Some(23)),
    (P8_13, 8, 13, Some(15)),
    (P8_14, 8, 14, Some(16)),
    (P8_15, 8, 15, Some(15)),
    (P9_00, 9, 0, Some(30)),
    (P9_01, 9, 1, Some(31)),
    (P9_02, 9, 2, Some(0)),
    (P9_03, 9, 3, Some(1)),
    (P9_04, 9, 4, Some(2)),
    (P9_05, 9, 5, Some(8)),
    (P9_06, 9, 6, Some(9)),
    (P9_07, 9, 7, Some(10)),
    (P9_08, 9, 8, Some(11)),
    (P9_09, 9, 9, Some(21)),
    (P9_10, 9, 10, Some(7)),
    (P9_11, 9, 11, Some(6)),
    (P9_12, 9, 12, Some(5)),
    (P9_13, 9, 13, Some(3)),
    (P9_14, 9, 14, Some(9)),
    (P9_15, 9, 15, Some(8)),
    (PA_00, 10, 0, Some(22)),
    (PA_01, 10, 1, Some(21)),
    (PA_02, 10, 2, Some(31)),
    (PA_03, 10, 3, Some(20)),
    (PA_04, 10, 4, Some(19)),
    (PA_05, 10, 5, Some(18)),
    (PA_06, 10, 6, Some(17)),
    (PA_07, 10, 7, Some(16)),
    (PA_08, 10, 8, Some(6)),
    (PA_09, 10, 9, Some(5)),
    (PA_10, 10, 10, Some(4)),
    (PA_11, 10, 11, Some(10)),
    (PA_12, 10, 12, Some(11)),
    (PA_13, 10, 13, Some(12)),
    (PA_14, 10, 14, Some(13)),
    (PA_15, 10, 15, Some(14)),
    (PB_00, 11, 0, Some(10)),
    (PB_01, 11, 1, Some(12)),
    (PB_02, 11, 2, Some(11)),
    (PB_03, 11, 3, Some(13)),
    (PB_04, 11, 4, Some(9)),
    (PB_05, 11, 5, Some(15)),
    (PB_06, 11, 6, Some(0)),
    (PB_07, 11, 7, Some(1)),
    (PC_00, 12, 0, Some(28)),
    (PC_01, 12, 1, Some(27)),
    (PC_02, 12, 2, Some(26)),
    (PC_03, 12, 3, Some(25)),
    (PC_04, 12, 4, Some(24)),
    (PC_05, 12, 5, Some(23)),
    (PC_06, 12, 6, Some(22)),
    (PC_07, 12, 7, Some(21)),
    (PC_08, 12, 8, Some(29)),
    (PC_09, 12, 9, Some(5)),
    (PC_10, 12, 10, Some(4)),
    (PC_11, 12, 11, Some(3)),
    (PC_12, 12, 12, Some(2)),
    (PC_13, 12, 13, Some(1)),
    (PC_14, 12, 14, Some(0)),
    (PC_15, 12, 15, Some(30)),
    (PD_00, 13, 0, Some(23)),
    (PD_01, 13, 1, Some(22)),
    (PD_02, 13, 2, Some(21)),
    (PD_03, 13, 3, Some(21)),
    (PD_04, 13, 4, Some(20)),
    (PD_05, 13, 5, Some(19)),
    (PD_06, 13, 6, Some(18)),
    (PD_07, 13, 7, Some(17)),
);

/// Initializes the Renesas RA HAL and returns available peripherals.
#[doc(hidden)]
#[must_use]
pub fn init() -> OptionalPeripherals {
    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    {
        use ra_metapac::{
            SYSTEM,
            system::vals::{Pckd, Prc0, Prc1, Prkey},
        };

        critical_section::with(|_| {
            let prcr = SYSTEM.prcr_s();
            prcr.write(|w| {
                w.set_prkey(Prkey::ProtectKey);
                w.set_prc0(Prc0::NotProtected);
                w.set_prc1(Prc1::NotProtected);
            });
            // Ensure PCLKD runs undivided (8 MHz on reset MOCO) for GPT32_0.
            SYSTEM.sckdivcr().modify(|w| w.set_pckd(Pckd::Div1));
            prcr.write(|w| {
                w.set_prkey(Prkey::ProtectKey);
                w.set_prc0(Prc0::Protected);
                w.set_prc1(Prc1::Protected);
            });
        });

        #[cfg(feature = "time")]
        time::init();
    }

    OptionalPeripherals::take()
}
