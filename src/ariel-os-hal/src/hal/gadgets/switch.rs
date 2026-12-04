//! Switches.
//!
//! A switch is conceptually composed of one or multiple [`SwitchPin`].
//! If the switch is a push-button, [`Button`](super::button::Button) can be used instead.

use core::marker::PhantomData;

use crate::gpio::{Input, Level, Pull};

use crate::hal::{IntoPeripheral, gpio::input::InputPin as HalInputPin};

#[cfg(feature = "external-interrupts")]
use crate::gpio::{IntEnabledInput, input::Error};

/// A pin of a switch.
/// Combines an input and an active [`Level`].
pub struct SwitchPin {
    input: Input<'static>,
    active: Level,
}

impl SwitchPin {
    /// Returns a configured [`SwitchPin`].
    #[must_use]
    pub fn new<P: HalInputPin + 'static>(
        pin: impl IntoPeripheral<'static, P>,
        pull: Pull,
        active: Level,
    ) -> Self {
        Self::builder(pin, pull, active).build()
    }

    /// Returns a [`SwitchPinBuilder`], allowing the underlying GPIO to
    /// be configured to use interrupts.
    #[must_use]
    pub fn builder<T: IntoPeripheral<'static, P>, P: HalInputPin + 'static>(
        pin: T,
        pull: Pull,
        active: Level,
    ) -> SwitchPinBuilder<T, P> {
        SwitchPinBuilder {
            pin,
            active,
            pull,
            _phantom: PhantomData,
        }
    }
}

/// A pin of a switch that relies on hardware interrupts.
/// Combines an input and an active [`Level`].
///
/// Provides `wait_for_X` methods.
#[cfg(feature = "external-interrupts")]
pub struct IntEnabledSwitchPin {
    input: IntEnabledInput<'static>,
    active: Level,
}

impl SwitchPin {
    /// Returns whether the pin is active.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.input.get_level() == self.active
    }

    /// Returns whether the pin is inactive.
    #[must_use]
    pub fn is_inactive(&self) -> bool {
        self.input.get_level() != self.active
    }
}

#[cfg(feature = "external-interrupts")]
impl IntEnabledSwitchPin {
    /// Returns whether the pin is active.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.input.get_level() == self.active
    }

    /// Returns whether the pin is inactive.
    #[must_use]
    pub fn is_inactive(&self) -> bool {
        self.input.get_level() != self.active
    }

    /// Waits for the pin to be active.
    /// Returns immediately if the pin is already active.
    pub async fn wait_for_active(&mut self) {
        if self.active == Level::High {
            self.input.wait_for_high().await;
        } else {
            self.input.wait_for_low().await;
        }
    }

    /// Waits for the pin to be inactive.
    /// Returns immediately if the pin is already inactive.
    pub async fn wait_for_inactive(&mut self) {
        if self.active == Level::High {
            self.input.wait_for_low().await;
        } else {
            self.input.wait_for_high().await;
        }
    }

    /// Waits for the input level to transition from inactive to active.
    pub async fn wait_for_activation_edge(&mut self) {
        if self.active == Level::High {
            self.input.wait_for_rising_edge().await;
        } else {
            self.input.wait_for_falling_edge().await;
        }
    }

    /// Waits for the input level to transition from active to inactive.
    pub async fn wait_for_deactivation_edge(&mut self) {
        if self.active == Level::High {
            self.input.wait_for_falling_edge().await;
        } else {
            self.input.wait_for_rising_edge().await;
        }
    }
}

/// Builder type for [`SwitchPin`] that can be obtained with [`SwitchPin::builder()`].
///
/// It mirrors [`InputBuilder`](crate::gpio::input::InputBuilder).
pub struct SwitchPinBuilder<T: IntoPeripheral<'static, P>, P: HalInputPin + 'static> {
    pin: T,
    active: Level,
    pull: Pull,
    _phantom: PhantomData<P>,
}

impl<T: IntoPeripheral<'static, P>, P: HalInputPin + 'static> SwitchPinBuilder<T, P> {
    /// Returns a [`SwitchPin`] by finalizing the builder.
    pub fn build(self) -> SwitchPin {
        SwitchPin {
            input: Input::new(self.pin, self.pull),
            active: self.active,
        }
    }

    /// Returns an [`IntEnabledSwitchPin`] by finalizing the builder.
    ///
    /// # Errors
    ///
    /// See [`InputBuilder::build_with_interrupt()`](crate::gpio::input::InputBuilder::build_with_interrupt).
    #[cfg(feature = "external-interrupts")]
    pub fn build_with_interrupt(self) -> Result<IntEnabledSwitchPin, Error> {
        Ok(IntEnabledSwitchPin {
            input: Input::builder(self.pin, self.pull).build_with_interrupt()?,
            active: self.active,
        })
    }
}

// Used in the board package.
#[doc(hidden)]
#[macro_export]
#[cfg(feature = "external-interrupts")]
macro_rules! impl_into_switch {
    ($name:ty) => {
        impl From<$name> for $crate::hal::switch::SwitchPin {
            fn from(value: $name) -> Self {
                $crate::hal::switch::SwitchPin::new(
                    value.pin,
                    value.pull,
                    value.active,
                )
            }
        }

        impl From<$name> for $crate::hal::switch::IntEnabledSwitchPin {
            fn from(value: $name) -> Self {
                $crate::hal::switch::SwitchPin::builder(
                    value.pin,
                    value.pull,
                    value.active,
                ).build_with_interrupt().unwrap()
            }
        }

    };
}

// Used in the board package.
#[doc(hidden)]
#[macro_export]
#[cfg(not(feature = "external-interrupts"))]
macro_rules! impl_into_switch {
    ($name:ty) => {
        impl From<$name> for $crate::hal::switch::SwitchPin {
            fn from(value: $name) -> Self {
                $crate::hal::switch::SwitchPin::new(
                    value.pin,
                    value.pull,
                    value.active,
                )
            }
        }
    };
}
