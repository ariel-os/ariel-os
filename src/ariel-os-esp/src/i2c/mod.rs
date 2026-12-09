//! Provides support for the I2C communication bus.

#[doc(alias = "master")]
pub mod controller;

#[doc(hidden)]
pub fn init(peripherals: &mut crate::OptionalPeripherals) {
    // Take all I2C peripherals and do nothing with them.
    cfg_select! {
        context = "esp32" => {
            let _ = peripherals.I2C0.take().unwrap();
            let _ = peripherals.I2C1.take().unwrap();
        }
        context = "esp32c2" => {
            let _ = peripherals.I2C0.take().unwrap();
        }
        context = "esp32c3" => {
            let _ = peripherals.I2C0.take().unwrap();
        }
        context = "esp32c5" => {
            let _ = peripherals.I2C0.take().unwrap();
        }
        context = "esp32c6" => {
            let _ = peripherals.I2C0.take().unwrap();
        }
        context = "esp32c61" => {
            let _ = peripherals.I2C0.take().unwrap();
        }
        context = "esp32h2" => {
            let _ = peripherals.I2C0.take().unwrap();
            let _ = peripherals.I2C1.take().unwrap();
        }
        context = "esp32h4" => {
            let _ = peripherals.I2C0.take().unwrap();
            let _ = peripherals.I2C1.take().unwrap();
        }
        context = "esp32p4" => {
            let _ = peripherals.I2C0.take().unwrap();
            let _ = peripherals.I2C1.take().unwrap();
        }
        context = "esp32s31" => {
            let _ = peripherals.I2C0.take().unwrap();
            let _ = peripherals.I2C1.take().unwrap();
        }
        context = "esp32s2" => {
            let _ = peripherals.I2C0.take().unwrap();
            let _ = peripherals.I2C1.take().unwrap();
        }
        context = "esp32s3" => {
            let _ = peripherals.I2C0.take().unwrap();
            let _ = peripherals.I2C1.take().unwrap();
        }
        _ => {
            compile_error!("this ESP32 chip is not supported");
        }
    }
}
