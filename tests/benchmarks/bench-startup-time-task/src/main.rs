#![no_main]
#![no_std]

use ariel_os::{
    debug::{ExitCode, exit},
    log::info,
    time::Instant,
};

#[ariel_os::task(autostart)]
async fn main() {
    let time = Instant::now();

    info!("Ticks taken to boot: {}", time.as_ticks());

    exit(ExitCode::SUCCESS);
}
