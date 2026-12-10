// @generated

pub mod pins {
    ariel_os_hal::define_leds![
        { field_name : led0, type_name : Led0, pin : P2_08, color : red, active : Low,
        aliases : [LED1_RED,] }, { field_name : led1, type_name : Led1, pin : P2_10,
        color : green, active : Low, aliases : [LED1_GREEN,] }, { field_name : led2,
        type_name : Led2, pin : P2_09, color : blue, active : Low, aliases : [LED1_BLUE,]
        },
    ];
    ariel_os_hal::define_buttons![
        { field_name : button0, type_name : Button0, pin : P0_00, pull : None, active :
        Low, aliases : [BTN1,] },
    ];
}
#[allow(unused_variables)]
pub fn init(peripherals: &mut ariel_os_hal::hal::OptionalPeripherals) {}
