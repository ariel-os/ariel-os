//! UART configuration.

#![expect(unsafe_code)]

use portable_atomic::{AtomicBool, Ordering};

use ariel_os_embassy_common::{impl_async_uart_for_driver_enum, uart::ConfigError};

use esp_hal::{
    Async,
    gpio::interconnect::{PeripheralInput, PeripheralOutput},
    peripherals,
    uart::Uart as EspUart,
};

/// UART interface configuration.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
pub struct Config {
    /// The baud rate at which UART should operate.
    pub baudrate: ariel_os_embassy_common::uart::Baudrate<Baudrate>,
    /// Number of data bits.
    pub data_bits: DataBits,
    /// Number of stop bits.
    pub stop_bits: StopBits,
    /// Parity mode used for the interface.
    pub parity: Parity,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            baudrate: ariel_os_embassy_common::uart::Baudrate::_115200,
            data_bits: DataBits::Data8,
            stop_bits: StopBits::Stop1,
            parity: Parity::None,
        }
    }
}

/// UART baud rate.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Baudrate {
    /// The baud rate at which UART should operate.
    baud: u32,
}

impl From<Baudrate> for u32 {
    fn from(baud: Baudrate) -> u32 {
        baud.baud
    }
}

impl From<u32> for Baudrate {
    fn from(baudrate: u32) -> Baudrate {
        Baudrate { baud: baudrate }
    }
}

impl From<ariel_os_embassy_common::uart::Baudrate<Self>> for Baudrate {
    fn from(baud: ariel_os_embassy_common::uart::Baudrate<Self>) -> Baudrate {
        match baud {
            ariel_os_embassy_common::uart::Baudrate::Hal(baud) => baud,
            ariel_os_embassy_common::uart::Baudrate::_2400 => Baudrate { baud: 2400 },
            ariel_os_embassy_common::uart::Baudrate::_4800 => Baudrate { baud: 4800 },
            ariel_os_embassy_common::uart::Baudrate::_9600 => Baudrate { baud: 9600 },
            ariel_os_embassy_common::uart::Baudrate::_19200 => Baudrate { baud: 19_200 },
            ariel_os_embassy_common::uart::Baudrate::_38400 => Baudrate { baud: 38_400 },
            ariel_os_embassy_common::uart::Baudrate::_57600 => Baudrate { baud: 57_600 },
            ariel_os_embassy_common::uart::Baudrate::_115200 => Baudrate { baud: 115_200 },
        }
    }
}

/// UART number of data bits.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum DataBits {
    /// 5 bits per character.
    Data5,
    /// 6 bits per character.
    Data6,
    /// 7 bits per character.
    Data7,
    /// 8 bits per character.
    Data8,
}

fn from_data_bits(databits: DataBits) -> esp_hal::uart::DataBits {
    match databits {
        DataBits::Data5 => esp_hal::uart::DataBits::_5,
        DataBits::Data6 => esp_hal::uart::DataBits::_6,
        DataBits::Data7 => esp_hal::uart::DataBits::_7,
        DataBits::Data8 => esp_hal::uart::DataBits::_8,
    }
}

impl From<ariel_os_embassy_common::uart::DataBits<Self>> for DataBits {
    fn from(databits: ariel_os_embassy_common::uart::DataBits<Self>) -> DataBits {
        match databits {
            ariel_os_embassy_common::uart::DataBits::Hal(bits) => bits,
            ariel_os_embassy_common::uart::DataBits::Data8 => DataBits::Data8,
        }
    }
}

/// Parity bit.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Parity {
    /// No parity bit.
    None,
    /// Even parity bit.
    Even,
    /// Odd parity bit.
    Odd,
}

fn from_parity(parity: Parity) -> esp_hal::uart::Parity {
    match parity {
        Parity::None => esp_hal::uart::Parity::None,
        Parity::Even => esp_hal::uart::Parity::Even,
        Parity::Odd => esp_hal::uart::Parity::Odd,
    }
}

impl From<ariel_os_embassy_common::uart::Parity<Self>> for Parity {
    fn from(parity: ariel_os_embassy_common::uart::Parity<Self>) -> Self {
        match parity {
            ariel_os_embassy_common::uart::Parity::Hal(parity) => parity,
            ariel_os_embassy_common::uart::Parity::None => Self::None,
            ariel_os_embassy_common::uart::Parity::Even => Self::Even,
        }
    }
}

/// UART number of stop bits.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum StopBits {
    /// One stop bit.
    Stop1,
    /// 1.5 stop bits.
    Stop1P5,
    /// Two stop bits.
    Stop2,
}

fn from_stop_bits(stop_bits: StopBits) -> esp_hal::uart::StopBits {
    match stop_bits {
        StopBits::Stop1 => esp_hal::uart::StopBits::_1,
        StopBits::Stop1P5 => esp_hal::uart::StopBits::_1p5,
        StopBits::Stop2 => esp_hal::uart::StopBits::_2,
    }
}

impl From<ariel_os_embassy_common::uart::StopBits<Self>> for StopBits {
    fn from(stopbits: ariel_os_embassy_common::uart::StopBits<Self>) -> Self {
        match stopbits {
            ariel_os_embassy_common::uart::StopBits::Hal(stopbits) => stopbits,
            ariel_os_embassy_common::uart::StopBits::Stop1 => StopBits::Stop1,
        }
    }
}

fn convert_error(_err: esp_hal::uart::ConfigError) -> ConfigError {
    ConfigError::ConfigurationNotSupported
}

macro_rules! define_uart_drivers {
    ($( $peripheral:ident ),* $(,)?) => {
        $(
            /// Peripheral-specific UART driver.
            pub struct $peripheral<'d> {
                uart: EspUart<'d, Async>
            }

            // Make this struct a compile-time-enforced singleton: having multiple statics
            // defined with the same name would result in a compile-time error.
            paste::paste! {
                #[allow(dead_code)]
                static [<PREVENT_MULTIPLE_ $peripheral>]: () = ();
            }

            // Ensure this peripheral has only one active Instance.
            paste::paste! {
                static [< ACTIVE_ $peripheral >]: AtomicBool = AtomicBool::new(false);
            }

            impl<'d> $peripheral<'d> {
                /// Returns a driver implementing embedded-io traits for this Uart
                /// peripheral.
                ///
                /// # Errors
                ///
                /// Returns [`ConfigError::ConfigurationNotSupported`] when the requested configuration
                /// cannot be applied to the peripheral.
                /// If the baud rate is not supported, this may be reported as a distinct
                /// [`ConfigError::BaudrateNotSupported`] error, or as
                /// [`ConfigError::ConfigurationNotSupported`].
                #[expect(clippy::new_ret_no_self)]
                pub fn new<RX: PeripheralInput<'d>, TX: PeripheralOutput<'d>>(
                    rx_pin: impl $crate::IntoPeripheral<'d, RX>,
                    tx_pin: impl $crate::IntoPeripheral<'d, TX>,
                    _rx_buf: &'d mut [u8],
                    _tx_buf: &'d mut [u8],
                    config: Config,
                ) -> Result<Uart<'d>, ConfigError> {

                    let uart_config = esp_hal::uart::Config::default()
                        .with_baudrate(config.baudrate.into())
                        .with_data_bits(from_data_bits(config.data_bits))
                        .with_stop_bits(from_stop_bits(config.stop_bits))
                        .with_parity(from_parity(config.parity));

                    // Check if we can initialize this peripheral (check if the value was previously false, set it to true).
                    paste::paste! {
                        if [< ACTIVE_ $peripheral >].swap(true, Ordering::AcqRel) {
                            panic!("UART peripheral already initialized")
                        }
                    }

                    // FIXME(safety): enforce that the init code indeed has run
                    // SAFETY: We check with an AtomicBool that only one instance of this peripheral
                    // is active at once.
                    let uart_peripheral = unsafe { peripherals::$peripheral::steal() };

                    let uart = EspUart::new(
                        uart_peripheral,
                        uart_config
                    )
                        .map_err(|e| {
                            // Turns out we didn't initialize it.
                            paste::paste! {
                                [< ACTIVE_ $peripheral >].store(false, Ordering::Release);
                            }
                            convert_error(e)
                        })?
                        .with_tx(tx_pin.into_hal_peripheral())
                        .with_rx(rx_pin.into_hal_peripheral())
                        .into_async();

                    Ok(Uart::$peripheral(Self { uart }))
                }
            }

            impl<'d> Drop for $peripheral<'d> {
                fn drop(&mut self) {
                    paste::paste! {
                        [< ACTIVE_ $peripheral >].store(false, Ordering::Release);
                    }
                }
            }
        )*

        /// Peripheral-agnostic UART driver.
        pub enum Uart<'d> {
            $(
                #[doc = concat!(stringify!($peripheral), " peripheral.")]
                $peripheral($peripheral<'d>)
            ),*
        }

        impl embedded_io_async::ErrorType for Uart<'_> {
            type Error = esp_hal::uart::IoError;
        }

        impl_async_uart_for_driver_enum!(Uart, $( $peripheral ),*);
    }
}

#[cfg(context = "esp32")]
define_uart_drivers!(UART0, UART1, UART2);
#[cfg(context = "esp32c2")]
define_uart_drivers!(UART0, UART1);
#[cfg(context = "esp32c3")]
define_uart_drivers!(UART0, UART1);
#[cfg(context = "esp32c5")]
define_uart_drivers!(UART0, UART1);
#[cfg(context = "esp32c6")]
define_uart_drivers!(UART0, UART1);
#[cfg(context = "esp32c61")]
define_uart_drivers!(UART0, UART1, UART2);
#[cfg(context = "esp32h2")]
define_uart_drivers!(UART0, UART1);
#[cfg(context = "esp32h4")]
define_uart_drivers!(UART0, UART1);
#[cfg(context = "esp32p4")]
define_uart_drivers!(UART0, UART1, UART2, UART3, UART4);
#[cfg(context = "esp32s31")]
define_uart_drivers!(UART0, UART1, UART2, UART3);
#[cfg(context = "esp32s2")]
define_uart_drivers!(UART0, UART1);
#[cfg(context = "esp32s3")]
define_uart_drivers!(UART0, UART1, UART2);

#[doc(hidden)]
pub fn init(peripherals: &mut crate::OptionalPeripherals) {
    // Take all UART peripherals and do nothing with them.
    cfg_select! {
        context = "esp32" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
            let _ = peripherals.UART2.take().unwrap();
        }
        context = "esp32c2" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
        }
        context = "esp32c3" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
        }
        context = "esp32c5" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
        }
        context = "esp32c6" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
        }
        context = "esp32c61" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
            // FIXME: ESP32-C61 has 3 UART controllers,
            // but esp-hal 1.1 is missing the third one.
            // let _ = peripherals.UART2.take().unwrap();
        }
        context = "esp32h2" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
        }
        context = "esp32h4" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
        }
        context = "esp32p4" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
            let _ = peripherals.UART2.take().unwrap();
            let _ = peripherals.UART3.take().unwrap();
            let _ = peripherals.UART4.take().unwrap();
        }
        context = "esp32s31" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
            let _ = peripherals.UART2.take().unwrap();
            let _ = peripherals.UART3.take().unwrap();
        }
        context = "esp32s2" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
        }
        context = "esp32s3" => {
            let _ = peripherals.UART0.take().unwrap();
            let _ = peripherals.UART1.take().unwrap();
            let _ = peripherals.UART2.take().unwrap();
        }
        _ => {
            compile_error!("this ESP32 chip is not supported");
        }
    }
}
