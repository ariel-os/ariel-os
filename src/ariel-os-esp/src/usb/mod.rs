use esp_hal::usb::otg::embassy_usb_device::Driver;
use static_cell::ConstStaticCell;

use crate::peripherals;

pub type UsbDriver = Driver<'static>;

cfg_select! {
    any(context = "esp32s2", context = "esp32s3") => {
        type UsbDp<'a> = peripherals::GPIO20<'a>;
        type UsbDm<'a> = peripherals::GPIO19<'a>;
    }
    context = "esp32p4" => {
        // TODO: has both USB FS and HS PHYs
        type UsbDp<'a> = peripherals::GPIO27<'a>;
        type UsbDm<'a> = peripherals::GPIO26<'a>;
    }
    context = "esp32h4" => {
        type UsbDp<'a> = peripherals::GPIO22<'a>;
        type UsbDm<'a> = peripherals::GPIO21<'a>;
    }
    _ => {
        compile_error!("The USB HS of ESP32-S31 is not supported yet.");
    }
}

pub struct Peripherals {
    usb: peripherals::USB_FS<'static>,

    usbdp: UsbDp<'static>,
    usbdm: UsbDm<'static>,
}

impl Peripherals {
    #[must_use]
    pub fn new(peripherals: &mut crate::OptionalPeripherals) -> Self {
        #[cfg(any(context = "esp32p4", context = "esp32h4"))]
        if esp_hal::efuse::read_bit(esp_hal::efuse::USB_PHY_SEL) {
            panic!(
                "USB PHY is swapped, but the USB driver does not support this configuration yet."
            );
        }

        Self {
            usb: peripherals.USB_FS.take().unwrap(),

            usbdp: cfg_select! {
                context = "esp32p4" => peripherals.GPIO27.take().unwrap(),
                context = "esp32h4" => peripherals.GPIO22.take().unwrap(),
                _ => peripherals.GPIO20.take().unwrap(),
            },

            usbdm: cfg_select! {
                context = "esp32p4" => peripherals.GPIO26.take().unwrap(),
                context = "esp32h4" => peripherals.GPIO21.take().unwrap(),
                _ => peripherals.GPIO19.take().unwrap(),
            },
        }
    }
}

pub fn driver(peripherals: Peripherals) -> UsbDriver {
    use esp_hal::usb::otg::{Usb, embassy_usb_device::Config};

    let usb = Usb::new_fs(peripherals.usb, peripherals.usbdp, peripherals.usbdm);

    // Buffer size copied from upstream. There's no hint about sizing.
    static EP_OUT_BUFFER: ConstStaticCell<[u8; 1024]> = ConstStaticCell::new([0u8; 1024]);
    let ep_out_buffer = EP_OUT_BUFFER.take();

    let config = Config::default();

    Driver::new(usb, ep_out_buffer, config)
}
