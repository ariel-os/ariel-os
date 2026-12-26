// @generated

pub mod pins {
    ariel_os_hal::define_buttons![
        { field_name : button0, type_name : Button0, pin : GPIO0, pull : Up, active :
        Low, aliases : [BOOT, G0, BTN2,] },
    ];
    ariel_os_hal::define_i2c_buses![
        { name : I2c0, peripheral : I2C0, sda : GPIO8, scl : GPIO9, aliases : [] }, {
        name : I2c1, peripheral : I2C1, sda : GPIO2, scl : GPIO1, aliases : [] },
    ];
}
#[allow(unused_variables)]
pub fn init(peripherals: &mut ariel_os_hal::hal::OptionalPeripherals) {}
