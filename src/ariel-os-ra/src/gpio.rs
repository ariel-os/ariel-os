//! Provides GPIO access for Renesas RA MCUs.

#![cfg_attr(all(context = "ra8p1", target_arch = "arm"), expect(unsafe_code))]

use embassy_hal_internal::{Peri, PeripheralType};

pub use ariel_os_embassy_common::gpio::UnsupportedSpeed as Speed;

#[cfg(feature = "external-interrupts")]
use ariel_os_embassy_common::gpio::input::InterruptError;

/// Logic level of a GPIO pin.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Level {
    /// Low logic level.
    Low,
    /// High logic level.
    High,
}

impl From<bool> for Level {
    fn from(val: bool) -> Self {
        if val { Self::High } else { Self::Low }
    }
}

/// Pull-up/pull-down configuration.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Pull {
    /// No pull resistor.
    None,
    /// Internal pull-up resistor.
    Up,
    /// Internal pull-down resistor (unsupported on RA8P1; treated as [`Pull::None`]).
    Down,
}

/// Available output drive strength settings.
#[derive(Copy, Clone, PartialEq, Eq, Default, Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum DriveStrength {
    /// Low drive capability.
    #[default]
    Low,
    /// Middle drive capability.
    Middle,
    /// High-speed high drive capability.
    HighSpeedHigh,
    /// High drive capability.
    High,
}

impl ariel_os_embassy_common::gpio::FromDriveStrength for DriveStrength {
    fn from(drive_strength: ariel_os_embassy_common::gpio::DriveStrength<Self>) -> Self {
        match drive_strength {
            ariel_os_embassy_common::gpio::DriveStrength::Hal(ds) => ds,
            ariel_os_embassy_common::gpio::DriveStrength::Lowest
            | ariel_os_embassy_common::gpio::DriveStrength::Standard => Self::Low,
            ariel_os_embassy_common::gpio::DriveStrength::Medium => Self::Middle,
            ariel_os_embassy_common::gpio::DriveStrength::High => Self::High,
            ariel_os_embassy_common::gpio::DriveStrength::Highest => Self::HighSpeedHigh,
        }
    }
}

/// Type-erased GPIO pin.
#[derive(Copy, Clone)]
pub struct AnyPin {
    port_pin: u8,
}

impl AnyPin {
    #[inline]
    pub(crate) const fn new(port: u8, pin: u8) -> Self {
        Self {
            port_pin: (port << 4) | (pin & 0x0F),
        }
    }

    #[inline]
    pub(crate) const fn port(self) -> u8 {
        self.port_pin >> 4
    }

    #[inline]
    pub(crate) const fn pin(self) -> u8 {
        self.port_pin & 0x0F
    }
}

impl PeripheralType for AnyPin {}

/// Sealed trait implemented by all GPIO pin peripherals.
pub trait Pin: crate::private::Sealed + PeripheralType + Into<AnyPin> + Sized {
    /// Port index (`0..=13`).
    const PORT: u8;
    /// Pin index within the port (`0..=15`).
    const PIN: u8;
    /// External IRQ channel (`0..=31`), if this pin supports ICU external interrupts.
    const IRQ_CHANNEL: Option<u8>;
}

#[cfg(all(context = "ra8p1", target_arch = "arm"))]
mod hw {
    use ra_metapac::{
        PFS, PORT0,
        common::{RW, Reg},
        pfs::{regs::Pin as PfsPin, vals::PortDrive},
        port::Port,
    };

    use super::{DriveStrength, Level, Pull};

    impl From<DriveStrength> for PortDrive {
        fn from(ds: DriveStrength) -> Self {
            match ds {
                DriveStrength::Low => Self::Low,
                DriveStrength::Middle => Self::Middle,
                DriveStrength::HighSpeedHigh => Self::HighSpeedHigh,
                DriveStrength::High => Self::High,
            }
        }
    }

    #[inline]
    pub(super) fn port_regs(port: u8) -> Port {
        // `PORT0..=PORTD` are spaced at 0x20-byte strides starting at `PORT0`,
        // with identical `pcntr1`/`pcntr2`/`pcntr3` register offsets.
        // SAFETY: `port` is validated in `0..=13` by pin construction.
        unsafe {
            Port::from_ptr(
                PORT0
                    .as_ptr()
                    .cast::<u8>()
                    .wrapping_add(usize::from(port) * 0x20)
                    .cast(),
            )
        }
    }

    #[inline]
    fn pfs_reg(port: u8, pin: u8) -> Reg<PfsPin, RW> {
        let index = usize::from(port) * 16 + usize::from(pin);
        // RA8P1 `R_PFS->PORT[port].PIN[pin]` uses a 16-pin stride per port
        // (`0x5040_0800 + index * 4`), well below `PWPR` at `0x0503`.
        // SAFETY: `port` in `0..=13` and `pin` in `0..=15` (`PORTD` has `0..=7`).
        unsafe { Reg::from_ptr(PFS.as_ptr().cast::<u32>().wrapping_add(index).cast()) }
    }

    pub(super) fn modify_pfs(port: u8, pin: u8, f: impl FnOnce(&mut PfsPin)) {
        critical_section::with(|_| {
            let pwpr = PFS.pwpr_s();
            pwpr.modify(|w| w.set_b0wi(false));
            pwpr.modify(|w| w.set_pfswe(true));

            pfs_reg(port, pin).modify(f);

            pwpr.modify(|w| w.set_pfswe(false));
            pwpr.modify(|w| w.set_b0wi(true));
        });
    }

    pub(super) fn configure_output(
        port: u8,
        pin: u8,
        initial: Level,
        drive_strength: DriveStrength,
    ) {
        use ra_metapac::pfs::vals::{OutputType, PortDirection, PortLevel, PortMode};

        modify_pfs(port, pin, |w| {
            w.set_pmr(PortMode::Gpio);
            w.set_asel(false);
            w.set_isel(false);
            w.set_pcr(false);
            w.set_ncodr(OutputType::Cmos);
            w.set_dscr(drive_strength.into());
            w.set_podr(match initial {
                Level::Low => PortLevel::Low,
                Level::High => PortLevel::High,
            });
            w.set_pdr(PortDirection::Output);
        });
    }

    pub(super) fn configure_input(port: u8, pin: u8, pull: Pull, enable_irq: bool) {
        use ra_metapac::pfs::vals::{PortDirection, PortMode};

        if pull == Pull::Down {
            ariel_os_log::warn!("Internal pull-down is not supported on RA8P1; using Pull::None");
        }

        modify_pfs(port, pin, |w| {
            w.set_pmr(PortMode::Gpio);
            w.set_asel(false);
            w.set_pdr(PortDirection::Input);
            w.set_pcr(pull == Pull::Up);
            w.set_isel(enable_irq);
        });
    }

    #[inline]
    pub(super) fn set_high(port: u8, pin: u8) {
        // Use 32-bit `PCNTR3` rather than 16-bit `posr`/`porr`, whose offsets are swapped in `ra-metapac` v0.3.6.
        port_regs(port)
            .pcntr3()
            .write(|w| w.set_posr(usize::from(pin), true));
    }

    #[inline]
    pub(super) fn set_low(port: u8, pin: u8) {
        // Use 32-bit `PCNTR3` rather than 16-bit `posr`/`porr`, whose offsets are swapped in `ra-metapac` v0.3.6.
        port_regs(port)
            .pcntr3()
            .write(|w| w.set_porr(usize::from(pin), true));
    }

    #[inline]
    pub(super) fn is_set_high(port: u8, pin: u8) -> bool {
        port_regs(port).pcntr1().read().podr(usize::from(pin))
    }

    #[inline]
    pub(super) fn read_input(port: u8, pin: u8) -> bool {
        port_regs(port).pcntr2().read().pidr(usize::from(pin))
    }
}

#[cfg(not(all(context = "ra8p1", target_arch = "arm")))]
mod hw {
    use super::{DriveStrength, Level, Pull};

    pub(super) fn modify_pfs(_port: u8, _pin: u8, _f: impl FnOnce(&mut ())) {}
    pub(super) fn configure_output(_: u8, _: u8, _: Level, _: DriveStrength) {}
    pub(super) fn configure_input(_: u8, _: u8, _: Pull, _: bool) {}
    pub(super) fn set_high(_: u8, _: u8) {}
    pub(super) fn set_low(_: u8, _: u8) {}
    pub(super) fn is_set_high(_: u8, _: u8) -> bool {
        false
    }
    pub(super) fn read_input(_: u8, _: u8) -> bool {
        false
    }
}

/// GPIO input driver.
pub struct Input<'d> {
    pin: Peri<'d, AnyPin>,
}

impl<'d> Input<'d> {
    /// Creates a new GPIO input.
    #[must_use]
    pub fn new<P: Pin>(pin: Peri<'d, P>, pull: Pull) -> Self {
        let any = pin.into();
        hw::configure_input(any.port(), any.pin(), pull, false);
        Self { pin: any }
    }

    /// Returns whether the input level is high.
    #[must_use]
    pub fn is_high(&self) -> bool {
        hw::read_input(self.pin.port(), self.pin.pin())
    }

    /// Returns whether the input level is low.
    #[must_use]
    pub fn is_low(&self) -> bool {
        !self.is_high()
    }

    /// Returns the current input logic level.
    #[must_use]
    pub fn get_level(&self) -> Level {
        self.is_high().into()
    }
}

impl Drop for Input<'_> {
    fn drop(&mut self) {
        hw::modify_pfs(self.pin.port(), self.pin.pin(), |w| {
            #[cfg(all(context = "ra8p1", target_arch = "arm"))]
            {
                w.set_pcr(false);
                w.set_isel(false);
            }
            #[cfg(not(all(context = "ra8p1", target_arch = "arm")))]
            let _ = w;
        });
    }
}

impl embedded_hal::digital::ErrorType for Input<'_> {
    type Error = core::convert::Infallible;
}

impl embedded_hal::digital::InputPin for Input<'_> {
    fn is_high(&mut self) -> Result<bool, Self::Error> {
        Ok(Input::is_high(self))
    }

    fn is_low(&mut self) -> Result<bool, Self::Error> {
        Ok(Input::is_low(self))
    }
}

/// GPIO output driver.
pub struct Output<'d> {
    pin: Peri<'d, AnyPin>,
}

impl<'d> Output<'d> {
    /// Creates a new GPIO output.
    #[must_use]
    pub fn new<P: Pin>(
        pin: Peri<'d, P>,
        initial_level: Level,
        drive_strength: DriveStrength,
    ) -> Self {
        let any = pin.into();
        hw::configure_output(any.port(), any.pin(), initial_level, drive_strength);
        Self { pin: any }
    }
}

impl embedded_hal::digital::ErrorType for Output<'_> {
    type Error = core::convert::Infallible;
}

impl embedded_hal::digital::OutputPin for Output<'_> {
    fn set_high(&mut self) -> Result<(), Self::Error> {
        hw::set_high(self.pin.port(), self.pin.pin());
        Ok(())
    }

    fn set_low(&mut self) -> Result<(), Self::Error> {
        hw::set_low(self.pin.port(), self.pin.pin());
        Ok(())
    }
}

impl embedded_hal::digital::StatefulOutputPin for Output<'_> {
    fn is_set_high(&mut self) -> Result<bool, Self::Error> {
        Ok(hw::is_set_high(self.pin.port(), self.pin.pin()))
    }

    fn is_set_low(&mut self) -> Result<bool, Self::Error> {
        Ok(!hw::is_set_high(self.pin.port(), self.pin.pin()))
    }
}

#[cfg(feature = "external-interrupts")]
mod exti {
    use core::{
        future::poll_fn,
        sync::atomic::{AtomicU32, Ordering},
        task::Poll,
    };

    use embassy_sync::waitqueue::AtomicWaker;

    use super::{AnyPin, Input, InterruptError, Level, Peri, Pin, Pull, hw};

    // Reserve IEL8..IEL39 for ICU_IRQ0..ICU_IRQ31.
    const IEL_IRQ_BASE: usize = 8;

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    const EXTI_INTERRUPTS: [ra_metapac::Interrupt; 32] = [
        ra_metapac::Interrupt::IEL8,
        ra_metapac::Interrupt::IEL9,
        ra_metapac::Interrupt::IEL10,
        ra_metapac::Interrupt::IEL11,
        ra_metapac::Interrupt::IEL12,
        ra_metapac::Interrupt::IEL13,
        ra_metapac::Interrupt::IEL14,
        ra_metapac::Interrupt::IEL15,
        ra_metapac::Interrupt::IEL16,
        ra_metapac::Interrupt::IEL17,
        ra_metapac::Interrupt::IEL18,
        ra_metapac::Interrupt::IEL19,
        ra_metapac::Interrupt::IEL20,
        ra_metapac::Interrupt::IEL21,
        ra_metapac::Interrupt::IEL22,
        ra_metapac::Interrupt::IEL23,
        ra_metapac::Interrupt::IEL24,
        ra_metapac::Interrupt::IEL25,
        ra_metapac::Interrupt::IEL26,
        ra_metapac::Interrupt::IEL27,
        ra_metapac::Interrupt::IEL28,
        ra_metapac::Interrupt::IEL29,
        ra_metapac::Interrupt::IEL30,
        ra_metapac::Interrupt::IEL31,
        ra_metapac::Interrupt::IEL32,
        ra_metapac::Interrupt::IEL33,
        ra_metapac::Interrupt::IEL34,
        ra_metapac::Interrupt::IEL35,
        ra_metapac::Interrupt::IEL36,
        ra_metapac::Interrupt::IEL37,
        ra_metapac::Interrupt::IEL38,
        ra_metapac::Interrupt::IEL39,
    ];

    static ACTIVE_IRQS: AtomicU32 = AtomicU32::new(0);
    static EXTI_WAKERS: [AtomicWaker; 32] = [const { AtomicWaker::new() }; 32];

    /// GPIO input with external interrupt support.
    pub struct IntEnabledInput<'d> {
        input: Input<'d>,
        irq_ch: u8,
    }

    impl<'d> IntEnabledInput<'d> {
        /// Creates a new interrupt-enabled GPIO input.
        ///
        /// # Errors
        ///
        /// Returns an error if the pin has no IRQ channel or the channel is already in use.
        pub(super) fn new<P: Pin>(pin: Peri<'d, P>, pull: Pull) -> Result<Self, InterruptError> {
            let Some(irq_ch) = P::IRQ_CHANNEL else {
                return Err(InterruptError::NoIntChannelAvailable);
            };
            let mask = 1u32 << irq_ch;
            if ACTIVE_IRQS.fetch_or(mask, Ordering::AcqRel) & mask != 0 {
                return Err(InterruptError::IntChannelAlreadyUsed);
            }

            let any: Peri<'d, AnyPin> = pin.into();
            hw::configure_input(any.port(), any.pin(), pull, true);
            Ok(Self {
                input: Input { pin: any },
                irq_ch,
            })
        }

        /// Returns whether the input level is high.
        #[must_use]
        pub fn is_high(&self) -> bool {
            self.input.is_high()
        }

        /// Returns whether the input level is low.
        #[must_use]
        pub fn is_low(&self) -> bool {
            self.input.is_low()
        }

        /// Returns the current input logic level.
        #[must_use]
        pub fn get_level(&self) -> Level {
            self.input.get_level()
        }

        /// Asynchronously waits until the input level is high.
        pub async fn wait_for_high(&mut self) {
            self.wait_level(Level::High).await;
        }

        /// Asynchronously waits until the input level is low.
        pub async fn wait_for_low(&mut self) {
            self.wait_level(Level::Low).await;
        }

        /// Asynchronously waits for a rising edge.
        pub async fn wait_for_rising_edge(&mut self) {
            self.wait_edge(Edge::Rising).await;
        }

        /// Asynchronously waits for a falling edge.
        pub async fn wait_for_falling_edge(&mut self) {
            self.wait_edge(Edge::Falling).await;
        }

        /// Asynchronously waits for either edge.
        pub async fn wait_for_any_edge(&mut self) {
            self.wait_edge(Edge::Both).await;
        }

        async fn wait_level(&mut self, target: Level) {
            let edge = match target {
                Level::High => Edge::Rising,
                Level::Low => Edge::Falling,
            };

            while self.get_level() != target {
                #[cfg(all(context = "ra8p1", target_arch = "arm"))]
                {
                    let ch = usize::from(self.irq_ch);
                    let _guard = IrqGuard { ch };
                    arm_irq(ch, edge);

                    poll_fn(|cx| {
                        if let Some(waker) = EXTI_WAKERS.get(ch) {
                            waker.register(cx.waker());
                        }
                        if self.get_level() == target
                            || ra_metapac::ICU.ielsr(IEL_IRQ_BASE + ch).read().iels() == 0
                        {
                            Poll::Ready(())
                        } else {
                            Poll::Pending
                        }
                    })
                    .await;
                }

                #[cfg(not(all(context = "ra8p1", target_arch = "arm")))]
                self.wait_edge(edge).await;
            }
        }

        async fn wait_edge(&mut self, edge: Edge) {
            #[cfg(all(context = "ra8p1", target_arch = "arm"))]
            {
                let ch = usize::from(self.irq_ch);
                let _guard = IrqGuard { ch };
                arm_irq(ch, edge);

                poll_fn(|cx| {
                    if let Some(waker) = EXTI_WAKERS.get(ch) {
                        waker.register(cx.waker());
                    }
                    if ra_metapac::ICU.ielsr(IEL_IRQ_BASE + ch).read().iels() == 0 {
                        Poll::Ready(())
                    } else {
                        Poll::Pending
                    }
                })
                .await;
            }

            #[cfg(not(all(context = "ra8p1", target_arch = "arm")))]
            {
                let _ = edge;
                let _ = &EXTI_WAKERS;
                let _ = IEL_IRQ_BASE;
                poll_fn(|_| Poll::<()>::Pending).await;
            }
        }
    }

    impl Drop for IntEnabledInput<'_> {
        fn drop(&mut self) {
            #[cfg(all(context = "ra8p1", target_arch = "arm"))]
            disarm_irq(usize::from(self.irq_ch));
            ACTIVE_IRQS.fetch_and(!(1u32 << self.irq_ch), Ordering::AcqRel);
        }
    }

    impl embedded_hal::digital::ErrorType for IntEnabledInput<'_> {
        type Error = core::convert::Infallible;
    }

    impl embedded_hal::digital::InputPin for IntEnabledInput<'_> {
        fn is_high(&mut self) -> Result<bool, Self::Error> {
            Ok(IntEnabledInput::is_high(self))
        }

        fn is_low(&mut self) -> Result<bool, Self::Error> {
            Ok(IntEnabledInput::is_low(self))
        }
    }

    impl embedded_hal_async::digital::Wait for IntEnabledInput<'_> {
        async fn wait_for_high(&mut self) -> Result<(), Self::Error> {
            IntEnabledInput::wait_for_high(self).await;
            Ok(())
        }

        async fn wait_for_low(&mut self) -> Result<(), Self::Error> {
            IntEnabledInput::wait_for_low(self).await;
            Ok(())
        }

        async fn wait_for_rising_edge(&mut self) -> Result<(), Self::Error> {
            IntEnabledInput::wait_for_rising_edge(self).await;
            Ok(())
        }

        async fn wait_for_falling_edge(&mut self) -> Result<(), Self::Error> {
            IntEnabledInput::wait_for_falling_edge(self).await;
            Ok(())
        }

        async fn wait_for_any_edge(&mut self) -> Result<(), Self::Error> {
            IntEnabledInput::wait_for_any_edge(self).await;
            Ok(())
        }
    }

    #[derive(Copy, Clone)]
    enum Edge {
        Falling,
        Rising,
        Both,
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    struct IrqGuard {
        ch: usize,
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    impl Drop for IrqGuard {
        fn drop(&mut self) {
            disarm_irq(self.ch);
        }
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    fn iel_interrupt(ch: usize) -> Option<ra_metapac::Interrupt> {
        EXTI_INTERRUPTS.get(ch).copied()
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    #[inline]
    fn irqcr_reg(
        ch: usize,
    ) -> ra_metapac::common::Reg<ra_metapac::icu_common::regs::Irqcr, ra_metapac::common::RW> {
        // RA8P1 places `NMICR` + 3 reserved bytes at `ICU_COMMON + 0x10..=0x13` between
        // `IRQCRa[0..16]` (`+0x00`) and `IRQCRb[0..16]` (`+0x14`), which `ra-metapac` v0.3.6 skips.
        let offset = if ch < 16 { ch } else { ch + 4 };
        // SAFETY: `ch` is in `0..32`, landing on `IRQCRa[ch]` or `IRQCRb[ch - 16]`.
        unsafe {
            ra_metapac::common::Reg::from_ptr(
                ra_metapac::ICU_COMMON
                    .as_ptr()
                    .cast::<u8>()
                    .wrapping_add(offset)
                    .cast(),
            )
        }
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    fn arm_irq(ch: usize, edge: Edge) {
        use cortex_m::peripheral::NVIC;
        use ra_metapac::{
            ICU,
            icu_common::vals::{Fclksel, Irqmd},
        };

        let Some(intr) = iel_interrupt(ch) else {
            return;
        };

        let irqmd = match edge {
            Edge::Falling => Irqmd::FallingEdge,
            Edge::Rising => Irqmd::RisingEdge,
            Edge::Both => Irqmd::AnyEdge,
        };

        critical_section::with(|_| {
            // Clear link before changing trigger polarity to avoid spurious edge latching.
            ICU.ielsr(IEL_IRQ_BASE + ch)
                .write_value(ra_metapac::icu::regs::Ielsr(0));

            irqcr_reg(ch).write(|w| {
                w.set_irqmd(irqmd);
                w.set_fclksel(Fclksel::Pclkb64);
                w.set_flten(true);
            });

            // `event.icu.irq{ch}` equals `ch + 1` (`0x01..=0x20`).
            let event = u16::try_from(ch + 1).unwrap_or(0);
            ICU.ielsr(IEL_IRQ_BASE + ch).write(|w| {
                w.set_iels(event);
                w.set_ir(false);
                w.set_dtce(false);
            });

            NVIC::unpend(intr);
            // SAFETY: `IEL8..=IEL39` handlers are defined below and bound to `ch`.
            unsafe { NVIC::unmask(intr) };
        });
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    fn disarm_irq(ch: usize) {
        use cortex_m::peripheral::NVIC;
        use ra_metapac::ICU;

        let Some(intr) = iel_interrupt(ch) else {
            return;
        };

        critical_section::with(|_| {
            NVIC::mask(intr);
            ICU.ielsr(IEL_IRQ_BASE + ch)
                .write_value(ra_metapac::icu::regs::Ielsr(0));
            NVIC::unpend(intr);
        });
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    fn on_exti_irq(ch: usize) {
        use ra_metapac::ICU;

        critical_section::with(|_| {
            let slot = IEL_IRQ_BASE + ch;
            // Disarm as one-shot and clear ICU status flag with read-back.
            ICU.ielsr(slot).write_value(ra_metapac::icu::regs::Ielsr(0));
            let _ = ICU.ielsr(slot).read();
        });
        if let Some(waker) = EXTI_WAKERS.get(ch) {
            waker.wake();
        }
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    macro_rules! impl_exti_irqs {
        ($(($fn_name:ident, $ch:expr)),* $(,)?) => {
            use ra_metapac::Interrupt as interrupt;

            $(
                #[ra_metapac::interrupt]
                fn $fn_name() {
                    on_exti_irq($ch);
                }
            )*
        };
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    impl_exti_irqs!(
        (IEL8, 0),
        (IEL9, 1),
        (IEL10, 2),
        (IEL11, 3),
        (IEL12, 4),
        (IEL13, 5),
        (IEL14, 6),
        (IEL15, 7),
        (IEL16, 8),
        (IEL17, 9),
        (IEL18, 10),
        (IEL19, 11),
        (IEL20, 12),
        (IEL21, 13),
        (IEL22, 14),
        (IEL23, 15),
        (IEL24, 16),
        (IEL25, 17),
        (IEL26, 18),
        (IEL27, 19),
        (IEL28, 20),
        (IEL29, 21),
        (IEL30, 22),
        (IEL31, 23),
        (IEL32, 24),
        (IEL33, 25),
        (IEL34, 26),
        (IEL35, 27),
        (IEL36, 28),
        (IEL37, 29),
        (IEL38, 30),
        (IEL39, 31),
    );
}

/// Input-specific types.
pub mod input {
    use embassy_hal_internal::Peri;

    #[cfg(feature = "external-interrupts")]
    use ariel_os_embassy_common::gpio::input::InterruptError;

    #[doc(hidden)]
    pub use super::{Input, Level, Pin as InputPin, Pull};

    #[cfg(feature = "external-interrupts")]
    #[doc(hidden)]
    pub use super::exti::IntEnabledInput;

    /// Whether inputs support configuring whether a Schmitt trigger is enabled.
    pub const SCHMITT_TRIGGER_CONFIGURABLE: bool = false;

    #[doc(hidden)]
    pub fn new<P: InputPin>(
        pin: Peri<'_, P>,
        pull: ariel_os_embassy_common::gpio::Pull,
        _schmitt_trigger: bool,
    ) -> Result<Input<'_>, core::convert::Infallible> {
        Ok(Input::new(pin, from_pull(pull)))
    }

    #[cfg(feature = "external-interrupts")]
    #[doc(hidden)]
    pub fn new_int_enabled<P: InputPin>(
        pin: Peri<'_, P>,
        pull: ariel_os_embassy_common::gpio::Pull,
        _schmitt_trigger: bool,
    ) -> Result<IntEnabledInput<'_>, InterruptError> {
        IntEnabledInput::new(pin, from_pull(pull))
    }

    ariel_os_embassy_common::define_from_pull!();
    ariel_os_embassy_common::define_into_level!();
}

/// Output-specific types.
pub mod output {
    use embassy_hal_internal::Peri;

    #[doc(hidden)]
    pub use super::{Output, Pin as OutputPin};

    /// Whether outputs support configuring their drive strength.
    pub const DRIVE_STRENGTH_CONFIGURABLE: bool = true;
    /// Whether outputs support configuring their speed/slew rate.
    pub const SPEED_CONFIGURABLE: bool = false;

    #[doc(hidden)]
    pub fn new<P: OutputPin>(
        pin: Peri<'_, P>,
        initial_level: ariel_os_embassy_common::gpio::Level,
        drive_strength: super::DriveStrength,
        _speed: super::Speed,
    ) -> Output<'_> {
        let initial_level = match initial_level {
            ariel_os_embassy_common::gpio::Level::Low => super::Level::Low,
            ariel_os_embassy_common::gpio::Level::High => super::Level::High,
        };
        Output::new(pin, initial_level, drive_strength)
    }
}
