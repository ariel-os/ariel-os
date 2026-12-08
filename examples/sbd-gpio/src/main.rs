#![no_main]
#![no_std]

use ariel_os_boards::pins;

use ariel_os::{
    hal::{button::IntEnabledButton, led::Led},
    time::Timer,
};

#[cfg(feature = "use-switches")]
use ariel_os::hal::switch::IntEnabledSwitchPin;

#[cfg(not(feature = "use-switches"))]
ariel_os::hal::group_peripherals!(Peripherals {
    led: pins::Led0,
    button: pins::Button0,
});

#[cfg(feature = "use-switches")]
ariel_os::hal::group_peripherals!(Peripherals {
    led: pins::Led0,
    button: pins::Button0,
    switch: pins::Switch0,
});

#[ariel_os::task(autostart, peripherals)]
async fn blinky(peripherals: Peripherals) {
    let mut led: Led = peripherals.led.into();

    let mut button: IntEnabledButton = peripherals.button.try_into().unwrap();

    #[cfg(feature = "use-switches")]
    let mut switch: IntEnabledSwitchPin = peripherals.switch.into_pins().0.try_into().unwrap();
    #[cfg(feature = "use-switches")]
    {
        ariel_os::log::info!("Waiting for the switch to be active");
        switch.wait_for_active().await;
        ariel_os::log::info!("Turning the switch off will end the program");
    }

    loop {
        #[cfg(feature = "use-switches")]
        if switch.is_inactive() {
            break;
        }

        let _ =
            embassy_futures::select::select(button.wait_for_pressed(), Timer::after_millis(300))
                .await;

        led.toggle();
        Timer::after_millis(100).await;
    }
}
