use std::env;
use std::path::PathBuf;

use ariel_os_buildutils::{
    context, context_any, copy_and_rerun_if_changed, env_var_and_rerun_if_changed,
};

fn main() {
    if !context("ariel-os") {
        // Platform-independent tooling.
        return;
    }

    // Put the linker scripts somewhere the linker can find them
    let out = &PathBuf::from(env::var_os("OUT_DIR").unwrap());

    if let Some(context) = context_any(&["esp32c2", "esp32c3", "cortex-m", "riscv"]) {
        let insert_somewhere = match context {
            "esp32c2" | "esp32c3" => "INSERT AFTER .rwdata_dummy;",
            "cortex-m" => "INSERT BEFORE .data;",
            "riscv" => "INSERT BEFORE .trap;",
            _ => "",
        };

        let region = match context {
            "cortex-m" => "RAM",
            "riscv" | "esp32c2" | "esp32c3" => "RWDATA",
            _ => unreachable!(),
        };

        let mut isr_stack_template = std::fs::read_to_string("isr_stack.ld.in").unwrap();
        isr_stack_template = isr_stack_template.replace("${INSERT_SOMEWHERE}", insert_somewhere);
        isr_stack_template = isr_stack_template.replace("${STACK_REGION}", region);
        std::fs::write(out.join("isr_stack.x"), &isr_stack_template).unwrap();
        println!("cargo:rerun-if-changed=isr_stack.ld.in");
    }

    if context("riscv") {
        let region_alias = if context_any(&["esp32c2", "esp32c3"]).is_some() {
            "REGION_ALIAS(FLASH, DROM)"
        } else if context_any(&["esp32c5", "esp32c6", "esp32c61", "esp32h2"]).is_some() {
            "REGION_ALIAS(FLASH, ROM)"
        } else {
            panic!("unexpected riscv platform");
        };
        std::fs::write(out.join("linkme-region-alias.x"), region_alias).unwrap();
    }

    if context("xtensa") {
        let isr_stacksize = env_var_and_rerun_if_changed("CONFIG_ISR_STACKSIZE")
            .expect("CONFIG_ISR_STACKSIZE env var not set");
        let template = std::fs::read_to_string("isr_stack_xtensa.ld.in")
            .unwrap()
            .replace("${ISR_STACKSIZE}", &isr_stacksize);
        std::fs::write(out.join("isr_stack_xtensa.x"), &template).unwrap();
        println!("cargo:rerun-if-changed=isr_stack_xtensa.ld.in");
    }

    copy_and_rerun_if_changed("linkme.x");
    copy_and_rerun_if_changed("eheap.x");
    copy_and_rerun_if_changed("keep-stack-sizes.x");

    #[cfg(feature = "memory-x")]
    {
        let layout_kind = cfg_select! {
            feature = "embassy-boot-loader" => ariel_os_nvm_layout::linker_script::LayoutKind::Bootloader {
                bootloader_section_size_pages: ariel_os_nvm_layout::helpers::u64_from_env_maybe("BOOTLOADER_SECTION_SIZE_PAGES")
            },
            feature = "embassy-boot-application" => ariel_os_nvm_layout::linker_script::LayoutKind::ApplicationPartition {
                bootloader_section_size_pages: ariel_os_nvm_layout::helpers::u64_from_env_maybe("BOOTLOADER_SECTION_SIZE_PAGES")
            },
            _ => ariel_os_nvm_layout::linker_script::LayoutKind::Direct {},
        };
        let inputs = ariel_os_nvm_layout::linker_script::Inputs {
            nvm: ariel_os_nvm_layout::Nvm::from_env(),
            ram: ariel_os_nvm_layout::Ram::from_env(),
            extra_sections: env_var_and_rerun_if_changed("CHIP_EXTRA_SECTIONS"),
            section_reserve_bytes: env_var_and_rerun_if_changed(
                "CHIP_MEMORY_SECTION_RESERVE_BYTES",
            ),
            ld_includes: env_var_and_rerun_if_changed("CHIP_LD_INCLUDES"),
            layout_kind,
        };
        ariel_os_nvm_layout::linker_script::write_memoryx(&inputs, out);
    }

    #[cfg(feature = "esp-partition")]
    {
        let layout_kind = cfg_select! {
            feature = "esp-device-update" => ariel_os_nvm_layout::partition_table::esp::LayoutKind::DualOta,
            _ => ariel_os_nvm_layout::partition_table::esp::LayoutKind::Single,
        };

        let inputs = ariel_os_nvm_layout::partition_table::esp::Inputs {
            layout_kind,
            nvm: ariel_os_nvm_layout::Nvm::from_env(),
        };
        let output_path = PathBuf::from(
            env_var_and_rerun_if_changed("ESP_PARTITION_TABLE_FILE")
                .expect("destination partition file path"),
        );
        ariel_os_nvm_layout::partition_table::esp::write_partition_table(&inputs, &output_path);

        // If the partition table file is deleted without Cargo's build-dir being deleted (which can
        // happen when using a shared Cargo build-dir), the partition table file needs to be
        // re-generated.
        ariel_os_buildutils::rerun_if_changed(&output_path.to_string_lossy());
    }

    println!("cargo:rustc-link-search={}", out.display());
}
