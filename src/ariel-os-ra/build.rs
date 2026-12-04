use std::{env, path::PathBuf};

use ariel_os_buildutils::context;

fn main() {
    if !context("ariel-os") {
        // Platform-independent tooling.
        return;
    }

    if context("ra") {
        let out = &PathBuf::from(env::var_os("OUT_DIR").unwrap());
        // `cortex-m-rt` links `-Tdevice.x`, while `ra-metapac` emits `ra-device.x`.
        std::fs::write(out.join("device.x"), "INCLUDE ra-device.x;\n").unwrap();
        println!("cargo:rustc-link-search={}", out.display());
    }

    println!("cargo:rerun-if-changed=build.rs");
}
