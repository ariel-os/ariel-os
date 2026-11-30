//! Push-buttons.

use core::marker::PhantomData;

use crate::hal::{IntoPeripheral, gpio::input::InputPin as HalInputPin};

use super::switch::SwitchPin;

use crate::gpio::{Level, Pull};

#[cfg(feature = "external-interrupts")]
use crate::{gpio::input::Error, hal::switch::IntEnabledSwitchPin};

/// Represents a push-button.
/// A push-button is typically a monostable tactile switch.
///
/// For generic switches, see [`switch`](super::switch).
pub struct Button {
    switch: SwitchPin,
}
/// Represents a push-button with interrupts enabled.
///
/// See [`Button`].
#[cfg(feature = "external-interrupts")]
pub struct IntEnabledButton {
    switch: IntEnabledSwitchPin,
}

impl Button {
    /// Returns a configured [`Button`].
    #[must_use]
    pub fn new<P: HalInputPin + 'static>(
        pin: impl IntoPeripheral<'static, P>,
        active: Level,
        pull: Pull,
    ) -> Self {
        Self::builder(pin, pull, active).build()
    }

    /// Returns a [`ButtonBuilder`], allowing the underlying GPIO to
    /// be configured to use interrupts.
    #[must_use]
    pub fn builder<T: IntoPeripheral<'static, P>, P: HalInputPin + 'static>(
        pin: T,
        pull: Pull,
        active: Level,
    ) -> ButtonBuilder<T, P> {
        ButtonBuilder {
            pin,
            active,
            pull,
            _phantom: PhantomData,
        }
    }
}

impl Button {
    /// Returns whether the push-button is currently in a pressed state.
    #[must_use]
    pub fn is_pressed(&self) -> bool {
        self.switch.is_active()
    }

    /// Returns whether the push-button is currently in a released state.
    #[must_use]
    pub fn is_released(&self) -> bool {
        self.switch.is_inactive()
    }
}

#[cfg(feature = "external-interrupts")]
impl IntEnabledButton {
    /// Returns whether the push-button is currently in a pressed state.
    #[must_use]
    pub fn is_pressed(&self) -> bool {
        self.switch.is_active()
    }
    /// Returns whether the push-button is currently in a released state.
    #[must_use]
    pub fn is_released(&self) -> bool {
        self.switch.is_inactive()
    }

    /// Waits for the push-button to be in a released state.
    /// Returns immediately if it is already released.
    pub fn wait_for_released(&mut self) -> impl Future<Output = ()> {
        self.switch.wait_for_inactive()
    }

    /// Waits for the push-button to be in a pressed state.
    /// Returns immediately if it is already being pressed.
    pub fn wait_for_pressed(&mut self) -> impl Future<Output = ()> {
        self.switch.wait_for_active()
    }

    /// Waits for the push-button to be pressed after first being in a released state.
    ///
    /// # Note
    ///
    /// No software debouncing is done.
    pub fn wait_for_next_press(&mut self) -> impl Future<Output = ()> {
        self.switch.wait_for_activation_edge()
    }

    /// Waits for the push-button to be released after first being in a pressed state.
    ///
    /// # Note
    ///
    /// No software debouncing is done.
    pub fn wait_for_next_release(&mut self) -> impl Future<Output = ()> {
        self.switch.wait_for_deactivation_edge()
    }
}

/// Builder type for [`Button`] that can be obtained with [`Button::builder`].
///
/// It mirrors [`InputBuilder`](crate::gpio::input::InputBuilder).
pub struct ButtonBuilder<T: IntoPeripheral<'static, P>, P: HalInputPin + 'static> {
    pin: T,
    active: Level,
    pull: Pull,
    _phantom: PhantomData<P>,
}

impl<T: IntoPeripheral<'static, P>, P: HalInputPin + 'static> ButtonBuilder<T, P> {
    /// Returns a [`Button`] by finalizing the builder.
    pub fn build(self) -> Button {
        Button {
            switch: SwitchPin::builder(self.pin, self.pull, self.active).build(),
        }
    }

    /// Returns an [`IntEnabledButton`] by finalizing the builder.
    ///
    /// # Errors
    ///
    /// See [`InputBuilder::build_with_interrupt()`](crate::gpio::input::InputBuilder::build_with_interrupt).
    #[cfg(feature = "external-interrupts")]
    pub fn build_with_interrupt(self) -> Result<IntEnabledButton, Error> {
        Ok(IntEnabledButton {
            switch: SwitchPin::builder(self.pin, self.pull, self.active).build_with_interrupt()?,
        })
    }
}
// Used in the board package.
#[cfg(not(feature = "external-interrupts"))]
#[doc(hidden)]
#[macro_export]
macro_rules! impl_button_inner {
    ($inner:ident) => {
        #[must_use]
        pub fn is_pressed(&self) -> bool {
            self.$inner.is_pressed()
        }

        #[must_use]
        pub fn is_released(&self) -> bool {
            self.$inner.is_released()
        }
    };
}

// Used in the board package.
#[cfg(feature = "external-interrupts")]
#[doc(hidden)]
#[macro_export]
macro_rules! impl_button_inner {
    ($inner:ident) => {
        /// Returns whether the push-button is currently in a pressed state.
        #[must_use]
        pub fn is_pressed(&self) -> bool {
            self.$inner.is_pressed()
        }

        /// Returns whether the push-button is currently released.
        #[must_use]
        pub fn is_released(&self) -> bool {
            self.$inner.is_released()
        }

        /// Waits for the push-button to be in a released state.
        /// Returns immediately if it is already released.
        pub fn wait_for_released(&mut self) -> impl Future<Output = ()> {
            self.$inner.wait_for_released()
        }

        /// Waits for the push-button to be in a pressed state.
        /// Returns immediately if it is already being pressed.
        pub fn wait_for_pressed(&mut self) -> impl Future<Output = ()> {
            self.$inner.wait_for_pressed()
        }

        /// Waits for the push-button to be pressed after first being released.
        ///
        /// # Note
        ///
        /// No software debouncing is done.
        pub fn wait_for_next_press(&mut self) -> impl Future<Output = ()> {
            self.$inner.wait_for_next_press()
        }

        /// Waits for the push-button to be pressed after first being released.
        ///
        /// # Note
        ///
        /// No software debouncing is done.
        pub fn wait_for_next_release(&mut self) -> impl Future<Output = ()> {
            self.$inner.wait_for_next_release()
        }
    };
}
