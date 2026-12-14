use std::{env, path::PathBuf};

fn main() {
    // Important: only homogeneous flash organizations are currently supported.
    // Trying to restrict the storage size to the subset of homogeneous flash would not work as it
    // could be pushed out of it by a large enough binary.
    let (storage_size_bytes, flash_page_size) = if !is_in_current_contexts(&["ariel-os"]) {
        // Dummy value for platform-independent tooling.
        (4096, 2048)
    } else if let Ok(page_size) =
        ariel_os_buildutils::env_var_and_rerun_if_changed("CHIP_NVM_PAGE_SIZE_BYTES")
        && !page_size.is_empty()
    {
        // The environment variable is only set when there is a single page size, i.e., when the
        // NVM organization is homogeneous.
        let page_size = if let Some(hex) = page_size.strip_prefix("0x") {
            u32::from_str_radix(hex, 16)
        } else {
            page_size.parse::<u32>()
        }
        .expect("valid page size");

        (2 * page_size, page_size)
    } else {
        panic!("MCU not supported");
    };

    // `sequential-storage` needs at least two flash pages.
    assert!(storage_size_bytes / flash_page_size >= 2);

    // Put the linker script somewhere the linker can find it
    let out = &PathBuf::from(env::var_os("OUT_DIR").unwrap());

    let mut storage_template = std::fs::read_to_string("storage.ld.in").unwrap();
    storage_template = storage_template.replace("${ALIGNMENT}", &format!("{flash_page_size}"));
    storage_template = storage_template.replace("${SIZE}", &format!("{storage_size_bytes}"));

    std::fs::write(out.join("storage.x"), &storage_template).unwrap();

    println!("cargo:rerun-if-env-changed=CARGO_CFG_CONTEXT");
    println!("cargo:rerun-if-changed=storage.ld.in");
    println!("cargo:rustc-link-search={}", out.display());
}

/// Returns whether any of the current `cfg` contexts is one of the given contexts.
fn is_in_current_contexts(contexts: &[&str]) -> bool {
    let Ok(context_var) = std::env::var("CARGO_CFG_CONTEXT") else {
        return false;
    };

    // Contexts cannot include commas.
    context_var.split(',').any(|c| contexts.contains(&c))
}
