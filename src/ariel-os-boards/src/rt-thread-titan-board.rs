// @generated

pub mod pins {
    ariel_os_hal::define_leds![
        { field_name : led0, type_name : Led0, pin : P0_13, color : red, active : Low,
        aliases : [LED1,] }, { field_name : led1, type_name : Led1, pin : P0_12, color :
        blue, active : Low, aliases : [LED2,] }, { field_name : led2, type_name : Led2,
        pin : P6_13, color : green, active : Low, aliases : [LED3,] },
    ];
    ariel_os_hal::define_buttons![
        { field_name : button0, type_name : Button0, pin : P1_10, pull : Up, active :
        Low, aliases : [] },
    ];
}
#[allow(unused_variables)]
pub fn init(peripherals: &mut ariel_os_hal::hal::OptionalPeripherals) {}
