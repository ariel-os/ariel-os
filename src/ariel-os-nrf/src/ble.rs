use embassy_executor::Spawner;

use nrf_sdc::{
    self as sdc, SoftdeviceController,
    mpsl::{self, MultiprotocolServiceLayer},
};

use static_cell::StaticCell;

use ariel_os_embassy_common::ble::{L2CAP_MTU, MAX_CONNS};
use ariel_os_log::debug;

use crate::irqs::Irqs;

pub type BleController = SoftdeviceController<'static>;

static MPSL: StaticCell<MultiprotocolServiceLayer<'_>> = StaticCell::new();
static SDC_MEM: StaticCell<sdc::Mem<SDC_MEM_SIZE>> = StaticCell::new();
static RNG: StaticCell<ariel_os_random::CryptoRngSend> = StaticCell::new();

// Default memory to allocate to the SoftDevice Controller (SDC), for one link with the default
// L2CAP buffers.
//
// During testing central mode needed 2912 bytes, peripheral mode needed 1448 bytes.
// Multirole (central + peripheral) needed 6080 bytes. Allocate more here if using extended features.

#[cfg(all(
    context = "nrf52",
    feature = "ble-peripheral",
    not(feature = "ble-central")
))]
const DEFAULT_SDC_MEM_SIZE: usize = 2880;
#[cfg(all(
    context = "nrf52",
    feature = "ble-central",
    not(feature = "ble-peripheral")
))]
const DEFAULT_SDC_MEM_SIZE: usize = 2912;
#[cfg(all(context = "nrf52", feature = "ble-peripheral", feature = "ble-central"))]
const DEFAULT_SDC_MEM_SIZE: usize = 6080;

#[cfg(all(
    context = "nrf53",
    feature = "ble-peripheral",
    not(feature = "ble-central")
))]
const DEFAULT_SDC_MEM_SIZE: usize = 4768;
#[cfg(all(
    context = "nrf53",
    feature = "ble-central",
    not(feature = "ble-peripheral")
))]
const DEFAULT_SDC_MEM_SIZE: usize = 4904;
#[cfg(all(context = "nrf53", feature = "ble-peripheral", feature = "ble-central"))]
const DEFAULT_SDC_MEM_SIZE: usize = 6080;
#[cfg(context = "nrf54l")]
const DEFAULT_SDC_MEM_SIZE: usize = 4720;

/// Memory to allocate to the SDC: the default above, unless `CONFIG_BLE_SDC_MEM_SIZE` sets it.
///
/// The SDC's need grows with the number of links and the size of their buffers, and it can only be
/// queried at runtime: when the buffer is too small, building the SDC fails and logs how many bytes
/// it needs.
const SDC_MEM_SIZE: usize = ariel_os_utils::usize_from_env_or!(
    "CONFIG_BLE_SDC_MEM_SIZE",
    DEFAULT_SDC_MEM_SIZE,
    "memory for the nRF SoftDevice Controller, in bytes"
);

const _: () = assert!(
    (MAX_CONNS == 1 && L2CAP_MTU == 27) || option_env!("CONFIG_BLE_SDC_MEM_SIZE").is_some(),
    "the default SoftDevice Controller memory fits one link with 27-byte buffers: \
     with CONFIG_BLE_MAX_CONNS or CONFIG_BLE_L2CAP_MTU raised, set CONFIG_BLE_SDC_MEM_SIZE"
);

// Size of the TX buffer (number of packets), minimum is 1, SoftDevice default is 3 (SDC_DEFAULT_TX_PACKET_COUNT).
const L2CAP_TXQ: u8 = 3;
// Size of the RX buffer (number of packets), minimum is 1, SoftDevice default is 2 (SDC_DEFAULT_RX_PACKET_COUNT).
const L2CAP_RXQ: u8 = 2;

/// Take BLE peripherals.
///
/// # Panics
///
/// When a peripheral was already taken.
#[cfg(context = "nrf52")]
fn take_peripherals<'a>(
    peripherals: &mut crate::OptionalPeripherals,
) -> (mpsl::Peripherals<'a>, sdc::Peripherals<'a>) {
    let mpsl_p = mpsl::Peripherals::new(
        peripherals.RTC0.take().unwrap(),
        peripherals.TIMER0.take().unwrap(),
        peripherals.TEMP.take().unwrap(),
        peripherals.PPI_CH19.take().unwrap(),
        peripherals.PPI_CH30.take().unwrap(),
        peripherals.PPI_CH31.take().unwrap(),
    );
    let sdc_p = sdc::Peripherals::new(
        peripherals.PPI_CH17.take().unwrap(),
        peripherals.PPI_CH18.take().unwrap(),
        peripherals.PPI_CH20.take().unwrap(),
        peripherals.PPI_CH21.take().unwrap(),
        peripherals.PPI_CH22.take().unwrap(),
        peripherals.PPI_CH23.take().unwrap(),
        peripherals.PPI_CH24.take().unwrap(),
        peripherals.PPI_CH25.take().unwrap(),
        peripherals.PPI_CH26.take().unwrap(),
        peripherals.PPI_CH27.take().unwrap(),
        peripherals.PPI_CH28.take().unwrap(),
        peripherals.PPI_CH29.take().unwrap(),
    );
    (mpsl_p, sdc_p)
}

/// Take BLE peripherals.
///
/// # Panics
///
/// When a peripheral was already taken.
#[cfg(context = "nrf53")]
fn take_peripherals<'a>(
    peripherals: &mut crate::OptionalPeripherals,
) -> (mpsl::Peripherals<'a>, sdc::Peripherals<'a>) {
    let mpsl_p = mpsl::Peripherals::new(
        peripherals.RTC0.take().unwrap(),
        peripherals.TIMER0.take().unwrap(),
        peripherals.TIMER1.take().unwrap(),
        peripherals.TEMP.take().unwrap(),
        peripherals.PPI_CH0.take().unwrap(),
        peripherals.PPI_CH1.take().unwrap(),
        peripherals.PPI_CH2.take().unwrap(),
    );
    let sdc_p = sdc::Peripherals::new(
        peripherals.PPI_CH3.take().unwrap(),
        peripherals.PPI_CH4.take().unwrap(),
        peripherals.PPI_CH5.take().unwrap(),
        peripherals.PPI_CH6.take().unwrap(),
        peripherals.PPI_CH7.take().unwrap(),
        peripherals.PPI_CH8.take().unwrap(),
        peripherals.PPI_CH9.take().unwrap(),
        peripherals.PPI_CH10.take().unwrap(),
        peripherals.PPI_CH11.take().unwrap(),
        peripherals.PPI_CH12.take().unwrap(),
    );
    (mpsl_p, sdc_p)
}

/// Take BLE peripherals.
///
/// # Panics
///
/// When a peripheral was already taken.
#[cfg(context = "nrf54l")]
fn take_peripherals<'a>(
    peripherals: &mut crate::OptionalPeripherals,
) -> (mpsl::Peripherals<'a>, sdc::Peripherals<'a>) {
    let mpsl_p = mpsl::Peripherals::new(
        peripherals.GRTC_CH7.take().unwrap(),
        peripherals.GRTC_CH8.take().unwrap(),
        peripherals.GRTC_CH9.take().unwrap(),
        peripherals.GRTC_CH10.take().unwrap(),
        peripherals.GRTC_CH11.take().unwrap(),
        peripherals.TIMER10.take().unwrap(),
        peripherals.TIMER20.take().unwrap(),
        peripherals.TEMP.take().unwrap(),
        peripherals.PPI10_CH0.take().unwrap(),
        peripherals.PPI20_CH1.take().unwrap(),
        peripherals.PPIB11_CH0.take().unwrap(),
        peripherals.PPIB21_CH0.take().unwrap(),
    );
    let sdc_p = sdc::Peripherals::new(
        peripherals.PPI00_CH1.take().unwrap(),
        peripherals.PPI00_CH3.take().unwrap(),
        peripherals.PPI10_CH1.take().unwrap(),
        peripherals.PPI10_CH2.take().unwrap(),
        peripherals.PPI10_CH3.take().unwrap(),
        peripherals.PPI10_CH4.take().unwrap(),
        peripherals.PPI10_CH5.take().unwrap(),
        peripherals.PPI10_CH6.take().unwrap(),
        peripherals.PPI10_CH7.take().unwrap(),
        peripherals.PPI10_CH8.take().unwrap(),
        peripherals.PPI10_CH9.take().unwrap(),
        peripherals.PPI10_CH10.take().unwrap(),
        peripherals.PPI10_CH11.take().unwrap(),
        peripherals.PPIB00_CH1.take().unwrap(),
        peripherals.PPIB00_CH2.take().unwrap(),
        peripherals.PPIB00_CH3.take().unwrap(),
        peripherals.PPIB10_CH1.take().unwrap(),
        peripherals.PPIB10_CH2.take().unwrap(),
        peripherals.PPIB10_CH3.take().unwrap(),
    );
    (mpsl_p, sdc_p)
}

/// Configures and initializes the nRF BLE driver.
///
/// # Panics
/// Panics if initialization fails on one of the components, such as MPSL or SDC.
pub fn build_controller(
    peripherals: &mut crate::OptionalPeripherals,
    spawner: Spawner,
) -> BleController {
    debug!("Initializing nRF BLE driver");
    let (mpsl_p, sdc_p) = take_peripherals(peripherals);

    #[allow(clippy::cast_possible_truncation)]
    let lfclk_cfg = mpsl::raw::mpsl_clock_lfclk_cfg_t {
        source: mpsl::raw::MPSL_CLOCK_LF_SRC_RC as u8,
        rc_ctiv: mpsl::raw::MPSL_RECOMMENDED_RC_CTIV as u8,
        rc_temp_ctiv: mpsl::raw::MPSL_RECOMMENDED_RC_TEMP_CTIV as u8,
        accuracy_ppm: mpsl::raw::MPSL_DEFAULT_CLOCK_ACCURACY_PPM as u16,
        skip_wait_lfclk_started: mpsl::raw::MPSL_DEFAULT_SKIP_WAIT_LFCLK_STARTED != 0,
    };

    let mpsl = MPSL.init(
        mpsl::MultiprotocolServiceLayer::new(mpsl_p, Irqs, lfclk_cfg)
            .expect("Failed to initialize MPSL"),
    );
    spawner.spawn(mpsl_task(mpsl).unwrap());

    let rng = RNG.init(ariel_os_random::crypto_rng_send());

    let sdc_mem = SDC_MEM.init(sdc::Mem::new());

    build_sdc(sdc_p, rng, mpsl, sdc_mem).expect("Failed to build SDC")
}

#[embassy_executor::task]
async fn mpsl_task(mpsl: &'static MultiprotocolServiceLayer<'static>) -> ! {
    debug!("Starting nRF MPSL task");
    mpsl.run().await
}

/// Builds the SoftDevice Controller (SDC) with the given peripherals and memory.
///
/// # Errors
///
/// An error is returned if the SDC cannot be built with the provided configuration.
/// The meaning of the errors code can be found in [nrfxlib](https://github.com/nrfconnect/sdk-nrfxlib/blob/3a14dbc326c385a0161fc122f72b6d9be308f7d6/softdevice_controller/include/sdc.h).
#[expect(
    clippy::doc_markdown,
    reason = "gets wrongly triggered for 'SoftDevice'"
)]
fn build_sdc<'d, const N: usize>(
    p: nrf_sdc::Peripherals<'d>,
    rng: &'d mut ariel_os_random::CryptoRngSend,
    mpsl: &'d MultiprotocolServiceLayer<'_>,
    mem: &'d mut sdc::Mem<N>,
) -> Result<nrf_sdc::SoftdeviceController<'d>, nrf_sdc::Error> {
    let builder = sdc::Builder::new()?;

    // Order matters here if we want multirole to work.

    #[cfg(feature = "ble-peripheral")]
    let builder = builder.support_adv();
    #[cfg(feature = "ble-central")]
    let builder = builder.support_scan();
    #[cfg(feature = "ble-peripheral")]
    let builder = builder.support_peripheral();
    #[cfg(feature = "ble-central")]
    let builder = builder.support_central();
    #[cfg(feature = "ble-peripheral")]
    #[allow(clippy::cast_possible_truncation)]
    let builder = builder.peripheral_count(MAX_CONNS as u8)?;
    #[cfg(feature = "ble-central")]
    let builder = builder.central_count(1)?;

    #[allow(clippy::cast_possible_truncation)]
    let builder = builder.buffer_cfg(L2CAP_MTU as u16, L2CAP_MTU as u16, L2CAP_TXQ, L2CAP_RXQ)?;

    builder.build(p, rng, mpsl, mem)
}
