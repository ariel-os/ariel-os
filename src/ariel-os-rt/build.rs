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
    memoryx::write_memoryx(out);

    #[cfg(feature = "esp-partition")]
    gen_esp_partition_table();

    println!("cargo:rustc-link-search={}", out.display());
}

#[cfg(feature = "memory-x")]
mod memoryx {
    use crate::helpers::{Nvm, Ram, u64_from_env_maybe};
    use ariel_os_buildutils::env_var_and_rerun_if_changed;
    use ld_memory::{MemorySection, Whence};
    use memsolve::{Memory, section::Section};

    /// Writes `memory.x` based on `CHIP_[RAM|NVM]_` (or hardcoded) to `$OUTDIR`.
    ///
    /// # Panics
    /// Panics if called outside of a known laze context.
    pub fn write_memoryx(out_dir: &std::path::Path) {
        // preflight
        if cfg!(all(
            feature = "embassy-boot",
            not(any(
                feature = "embassy-boot-loader",
                feature = "embassy-boot-application"
            ))
        )) {
            panic!(
                "feature \"embassy-boot\" selected but not any of [\"embassy-boot-loader\", \"embassy-boot-application\"]"
            );
        }

        // Gather chip NVM & RAM config
        let nvm = Nvm::from_env();
        let ram = Ram::from_env();
        let chip = {
            memsolve::chip::Chip::new(nvm.page_size, nvm.start_address, nvm.total_size).unwrap()
        };

        // define NVM layout
        let mut layout = memsolve::Memory::new(chip);

        #[cfg(not(feature = "embassy-boot"))]
        layout_default(&mut layout);

        #[cfg(feature = "embassy-boot")]
        layout_embassy_boot(&mut layout);

        let mut memory = layout
            .resolve_layout()
            .expect("Unable to resolve nvm layout")
            .into_memory();

        let ram_section = MemorySection::new("RAM", ram.start_address, ram.size).attrs("rwx");

        memory = memory.add_section(ram_section);

        // get & add extra sections from environment variable
        memory = handle_extra_sections(memory);
        memory = handle_reserve_bytes(memory);

        let section_range_constants = create_section_range_constants(&memory);
        std::fs::write(out_dir.join("linker_sections.rs"), &section_range_constants).unwrap();

        let mut memory_content = memory.to_ldmemory();

        // get & add filenames to include in memory.x
        handle_ld_includes(&mut memory_content);

        std::fs::write(out_dir.join("memory.x"), &memory_content).unwrap();
    }

    /// Builds a `String` with Rust constants for each section in `memory`.
    fn create_section_range_constants(memory: &ld_memory::Memory) -> String {
        // So previously we've renamed these sections to `FLASH` using the memsolve `linker_name`
        // mechanism (see `fix_linker_name()`).
        // Then we create ld_memory sections.
        // For exporting, having the previous names actually makes more sense so the section ranges
        // have distinct and consistent names, so we reverse the renaming here before generating the
        // range constants.
        fn fix_section_name(name: &str) -> &str {
            #[cfg(feature = "embassy-boot-loader")]
            if name == "FLASH" {
                return "BOOTLOADER";
            }
            #[cfg(feature = "embassy-boot-application")]
            if name == "FLASH" {
                return "ACTIVE";
            }
            name
        }

        use std::fmt::Write as _;
        let mut s = String::new();
        for section in memory.sections() {
            let (name, from, to) = (
                fix_section_name(section.get_name()),
                section.get_origin(),
                section.get_origin() + section.get_length(),
            );
            let _ = writeln!(s, "pub const {name}: core::ops::Range<u32> = {from}..{to};");
        }
        s
    }

    /// Configures the default (no bootloader, all flash for application) layout.
    #[allow(clippy::missing_panics_doc, reason = "constant name is always correct")]
    #[allow(unused, reason = "use depending on features")]
    fn layout_default(layout: &mut Memory<()>) {
        layout.add_section(
            Section::new("FLASH")
                .unwrap()
                .set_maximize(true)
                .set_boot(true),
        );
    }

    /// Configures the ariel-os-bootloader / embassy-boot compatible layout.
    #[allow(
        clippy::missing_panics_doc,
        reason = "constant names are always correct"
    )]
    #[allow(unused, reason = "use depending on features")]
    fn layout_embassy_boot(layout: &mut Memory<()>) {
        fn fix_linker_name(section: Section<()>) -> Section<()> {
            // Here, after creating the sections with distinct `BOOTLOADER` and `APPLICATION` as names,
            // we rename the one actually used back to `FLASH`, as that is what the linker script
            // expects.
            // Also see `fix_section_name()`.
            #[cfg(feature = "embassy-boot-loader")]
            if section.name == "BOOTLOADER" {
                return section.set_linker_name("FLASH").unwrap();
            }
            #[cfg(feature = "embassy-boot-application")]
            if section.name == "ACTIVE" {
                return section.set_linker_name("FLASH").unwrap();
            }
            section
        }

        // Going with a conservative default of `6` here, which fits embassy boot + logging.
        let bootloader_size_pages =
            u64_from_env_maybe("BOOTLOADER_SECTION_SIZE_PAGES").unwrap_or(6);

        layout.add_section(fix_linker_name(
            Section::new("BOOTLOADER")
                .unwrap()
                .set_pages(bootloader_size_pages)
                .set_boot(true),
        ));

        layout.add_section(Section::new("BOOTLOADER_STATE").unwrap().set_pages(1));
        layout.add_section(fix_linker_name(
            Section::new("ACTIVE").unwrap().set_maximize(true),
        ));
        layout.add_section(
            Section::new("DFU")
                .unwrap()
                .set_maximize(true)
                .set_relative_pages(1),
        );
    }

    /// Parses `CHIP_EXTRA_SECTIONS`.
    /// # Panics
    /// Panics on invalid format (as defined by `ld_memory::parse::parse_section()`).
    fn handle_extra_sections(mut memory: ld_memory::Memory) -> ld_memory::Memory {
        if let Ok(value) = &env_var_and_rerun_if_changed("CHIP_EXTRA_SECTIONS") {
            let split = value.split(',');
            for entry in split {
                if entry.is_empty() {
                    continue;
                }
                let section = ld_memory::parse::parse_section(entry).expect("Parsing section");
                memory = memory.add_section(section);
            }
        }
        memory
    }

    /// Parses `CHIP_MEMORY_SECTION_RESERVE_BYTES`.
    ///
    /// Format is
    /// `CHIP_MEMORY_SECTION_RESERVE_BYTES="<section_name>:<new_section_name>:<len_in_bytes>"`.
    /// Multiple entries (comma separated) are supported.
    ///
    /// # Panics
    /// Panics on invalid format.
    fn handle_reserve_bytes(mut memory: ld_memory::Memory) -> ld_memory::Memory {
        if let Ok(value) = &env_var_and_rerun_if_changed("CHIP_MEMORY_SECTION_RESERVE_BYTES") {
            let split = value.split(',');
            for entry in split {
                if entry.is_empty() {
                    continue;
                }
                let mut parts = entry.splitn(3, ':');
                assert!(
                    parts.clone().count() == 3,
                    "CHIP_MEMORY_SECTION_RESERVE_BYTES format mismatch, expected \"<section_name>:<new_section_name>:<len_in_bytes>\""
                );
                let section_name = parts.next().unwrap();
                let new_section_name = parts.next().unwrap();
                let len_str = parts.next().unwrap();

                let len: u64 = len_str.parse().expect("len does not parse as u64");

                memory = memory
                    .split_section(section_name, new_section_name, len, Whence::Beginning)
                    .unwrap();
            }
        }
        memory
    }

    /// Parses `CHIP_LD_INCLUDES`.
    fn handle_ld_includes(memory_content: &mut String) {
        use std::fmt::Write as _;
        if let Ok(value) = &env_var_and_rerun_if_changed("CHIP_LD_INCLUDES") {
            let split = value.split(',');
            for entry in split {
                if entry.is_empty() {
                    continue;
                }
                write!(memory_content, "\nINCLUDE {entry}\n").unwrap();
            }
        }
    }
}

/// Generate the esp32 partition table.
///
/// This is the esp-idf default bootloader setup.
/// For reference, this is based on:
/// [1] <https://docs.espressif.com/projects/esp-idf/en/v6.1/esp32c3/api-guides/partition-tables.html#offset-size/>
/// [2] <https://github.com/esp-rs/espflash/blob/1ada950954af4556fb29ceb9f5b5edf11d7f2e8a/espflash/src/image_format/idf.rs#L796-L824/>.
///
/// # Panics
/// Panics if called outside of a known laze context.
#[cfg(feature = "esp-partition")]
fn gen_esp_partition_table() {
    use esp_idf_part::{AppType, DataType, Type};
    use helpers::Nvm;
    use memsolve::{Memory, chip::Chip, section::Section};

    // Includes the bootloader and partition table.
    // [2] uses this total number on all esp chips.
    const ESP_NVM_RESERVED_BYTES: u64 = 0x9000;

    // Gather chip NVM config
    let mut nvm = Nvm::from_env();

    // apply esp-idf default bootloader & partition table gap
    nvm.start_address += ESP_NVM_RESERVED_BYTES;
    nvm.total_size -= ESP_NVM_RESERVED_BYTES;

    let chip = Chip::new(nvm.page_size, nvm.start_address, nvm.total_size).unwrap();

    // define NVM layout
    let mut memory = Memory::new(chip);

    memory.add_section(
        Section::new("nvs")
            .unwrap()
            .set_size(0x6000)
            .set_address(nvm.start_address)
            .add_esp_metadata(Type::Data, DataType::Nvs),
    );
    memory.add_section(
        Section::new("phy_init")
            .unwrap()
            .set_size(0x1000)
            .set_address(0xf000)
            .add_esp_metadata(Type::Data, DataType::Phy),
    );

    if cfg!(not(feature = "esp-device-update")) {
        memory.add_section(
            Section::new("factory")
                .unwrap()
                .set_maximize(true)
                // The alignment needs to be 0x10000, see [1].
                // We believe this is due to NVS MMU limitations.
                .set_address_align(0x10000)
                .add_esp_metadata(Type::App, AppType::Factory),
        );
    } else {
        // See https://docs.espressif.com/projects/esp-idf/en/latest/esp32/api-reference/system/ota.html.
        // Not using "factory" partition so this is more in line with the embassy boot a/b setup.
        memory.add_section(
            Section::new("ota_0")
                .unwrap()
                .set_maximize(true)
                .set_address_align(0x10000)
                .add_esp_metadata(Type::App, AppType::Ota_0),
        );
        memory.add_section(
            Section::new("ota_1")
                .unwrap()
                .set_maximize(true)
                .set_address_align(0x10000)
                .add_esp_metadata(Type::App, AppType::Ota_1),
        );
        memory.add_section(
            Section::new("otadata")
                .unwrap()
                // Upstream says "The OTA data partition is two flash sectors (0x2000 bytes) in
                // size".
                .set_size(0x2000)
                // page aligned
                .set_address_align(0x1000)
                .add_esp_metadata(Type::Data, DataType::Ota),
        );
    }

    let layout = memory.resolve_layout().unwrap();
    let partition_table = layout.into_esp_partition().to_csv().unwrap();

    // Construct a canonical path below `$OUT_DIR/ to put ${app}-partitions.csv`.
    // This needs to match what `laze` expects.
    // TODO: encoding ${app} here actually format!es a rerun for every application,
    // as that obviously changes for every application.
    let path = {
        let filename = format!(
            "{}-partitions.csv",
            env_var_and_rerun_if_changed("CONFIG_APPLICATION").unwrap()
        );

        let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());

        // Cargo 1.100 uses `<crate>/hash/out`, pre-1.100 uses `<crate>-hash/out`.
        // This beast checks if <out>/../../ equals `ariel-os-rt` and selects which variant we're
        // on based on that.
        let n = match out_dir
            .ancestors()
            .nth(2)
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .as_ref()
        {
            "ariel-os-rt" => 4,
            _ => 3,
        };

        out_dir.ancestors().nth(n).unwrap().join(filename)
    };

    std::fs::write(path, partition_table).unwrap();
}

#[allow(unused, reason = "use depending on features")]
mod helpers {
    use ariel_os_buildutils::env_var_and_rerun_if_changed;

    /// Struct holding Non Volatile Memory info.
    pub struct Nvm {
        pub total_size: u64,
        pub start_address: u64,
        pub page_size: u64,
    }

    impl Nvm {
        /// Get NVM info from environment variables.
        /// # Panics
        /// Panics on invalid or missing `CHIP_NVM_*` values.
        /// Panic if total nvm size is not page aligned.
        pub fn from_env() -> Nvm {
            let nvm_start = u64_from_env("CHIP_NVM_START_ADDRESS");
            let nvm_size = u64_from_env("CHIP_NVM_SIZE_BYTES");
            let nvm_page_size = u64_from_env("CHIP_NVM_PAGE_SIZE_BYTES");
            assert!(nvm_page_size != 0 && nvm_size.is_multiple_of(nvm_page_size));

            Nvm {
                start_address: nvm_start,
                page_size: nvm_page_size,
                total_size: nvm_size,
            }
        }
    }

    /// Get RAM info.
    ///
    pub struct Ram {
        pub start_address: u64,
        pub size: u64,
    }

    impl Ram {
        /// Get RAM info from environment variables.
        /// # Panics
        /// Panics on invalid or missing `CHIP_RAM_*` values.
        pub fn from_env() -> Ram {
            let start_address = u64_from_env("CHIP_RAM_START_ADDRESS");
            let size = u64_from_env("CHIP_RAM_SIZE_BYTES");
            Ram {
                start_address,
                size,
            }
        }
    }

    /// Parses a number, supporting hexadecimal and decimal format.
    ///
    /// # Errors
    ///
    /// Returns ``std::num::ParseIntError`` when the number is neither decimal, nor hexadecimal.
    fn parse_dec_or_hex(input: &str) -> Result<u64, std::num::ParseIntError> {
        if let Some(hex) = input.strip_prefix("0x") {
            u64::from_str_radix(hex, 16)
        } else {
            input.parse::<u64>()
        }
    }

    /// Get an u64 value (hex or dec) from env or panic.
    /// # Panics
    /// Panics if the env var is not set or does not parse as `u64` in hex or decimal.
    pub fn u64_from_env(key: &'static str) -> u64 {
        parse_dec_or_hex(
            &env_var_and_rerun_if_changed(key).unwrap_or_else(|_| panic!("{key} env var not set")),
        )
        .unwrap_or_else(|_| panic!("{key} is not a decimal or hex value"))
    }

    /// Get an u64 value (hex or dec) from env, if set and it parses correctly.
    /// # Panics
    /// Panics then `key` is in env but does not parse as `u64` in hex or decimal.
    pub fn u64_from_env_maybe(key: &'static str) -> Option<u64> {
        if let Ok(value) = &env_var_and_rerun_if_changed(key) {
            Some(
                parse_dec_or_hex(value)
                    .unwrap_or_else(|_| panic!("{key} is not a decimal or hex value")),
            )
        } else {
            None
        }
    }
}
