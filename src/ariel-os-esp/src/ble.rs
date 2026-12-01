use ariel_os_embassy_common::ble::MAX_CONNS;
use bt_hci::controller::ExternalController;
use embassy_executor::Spawner;
use esp_radio::ble::{Config, controller::BleConnector};

/// Number of command slots for the BLE driver.
pub const SLOTS: usize = 10;

pub type BleController = ExternalController<BleConnector<'static>, SLOTS>;

pub fn build_controller<'a>(
    peripherals: &mut esp_hal::peripherals::OptionalPeripherals,
    _spawner: Spawner,
) -> BleController {
    // The controller's own limit, as many links as the host takes (`CONFIG_BLE_MAX_CONNS`).
    #[allow(clippy::cast_possible_truncation)]
    let config = Config::default().with_max_connections(MAX_CONNS as _);
    let connector = BleConnector::new(peripherals.BT.take().unwrap(), config).unwrap();
    ExternalController::new(connector)
}
