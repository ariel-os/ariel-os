//! Common BLE types to be used across different HALs.

use static_cell::StaticCell;
use trouble_host::{HostResources, prelude::DefaultPacketPool};

/// Size of the L2CAP buffers the controller is configured with, on controllers that take one (the SDC
/// on nRF). 27 should work for all BLE versions.
///
/// Since bluetooth 4.2, this can be increased to 251 bytes, with `CONFIG_BLE_L2CAP_MTU`.
pub const L2CAP_MTU: usize = ariel_os_utils::usize_from_env_or!(
    "CONFIG_BLE_L2CAP_MTU",
    27,
    "size of the BLE controller's L2CAP buffers"
);

/// Maximum number of concurrent connections to be handled by the BLE stack, minimum 1.
///
/// Set it with `CONFIG_BLE_MAX_CONNS`.
pub const MAX_CONNS: usize = ariel_os_utils::usize_from_env_or!(
    "CONFIG_BLE_MAX_CONNS",
    1,
    "maximum number of concurrent BLE connections"
);
/// Maximum number of concurrent channels to be handled by the BLE stack (not including GATT), minimum 1.
///
/// Set it with `CONFIG_BLE_MAX_CHANNELS`.
pub const MAX_CHANNELS: usize = ariel_os_utils::usize_from_env_or!(
    "CONFIG_BLE_MAX_CHANNELS",
    1,
    "maximum number of concurrent BLE L2CAP channels"
);

const _: () = assert!(MAX_CONNS >= 1, "CONFIG_BLE_MAX_CONNS must be at least 1");
const _: () = assert!(
    MAX_CHANNELS >= 1,
    "CONFIG_BLE_MAX_CHANNELS must be at least 1"
);

static HOST_RESOURCES: StaticCell<BleHostResources> = StaticCell::new();

/// Alias for the BLE host resources, setting the generic parameters to the constants for convenience.
///
/// The last parameter is the number of advertising sets: one.
pub type BleHostResources = HostResources<DefaultPacketPool, MAX_CONNS, MAX_CHANNELS, 1>;

/// Initializes the BLE host resources.
///
/// Call this function to get the `HostResources` instance that can be used to initialize the trouBLE stack.
pub fn get_ble_host_resources() -> &'static mut BleHostResources {
    HOST_RESOURCES.init(HostResources::new())
}

/// Configuration for the BLE stack.
pub struct Config {
    /// The address of the BLE device.
    pub address: trouble_host::Address,
}

/// Default address, this one is used in the trouBLE examples, needs to be changed/randomized in production.
impl Default for Config {
    fn default() -> Self {
        Self {
            address: trouble_host::Address::random([0xff, 0x8f, 0x1a, 0x05, 0xe4, 0xff]),
        }
    }
}
