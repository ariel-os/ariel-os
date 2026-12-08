use ld_memory::{MemorySection, Whence};

use crate::{Nvm, Ram};

pub struct Inputs {
    pub nvm: Nvm,
    pub ram: Ram,
    pub extra_sections: Result<String, std::env::VarError>,
    pub section_reserve_bytes: Result<String, std::env::VarError>,
    pub ld_includes: Result<String, std::env::VarError>,
    pub layout_kind: LayoutKind,
}

pub enum LayoutKind {
    Direct {},
    Bootloader {
        bootloader_section_size_pages: Option<u64>,
    },
    ApplicationPartition {
        bootloader_section_size_pages: Option<u64>,
    },
}

#[derive(Debug)]
struct Outputs {
    memoryx: String,
    linker_sections: String,
}

/// Writes `memory.x` based on `CHIP_[RAM|NVM]_` (or hardcoded) to `$OUTDIR`.
///
/// # Panics
/// Panics if called outside of a known laze context.
pub fn write_memoryx(inputs: &Inputs, out_dir: &std::path::Path) {
    let outputs = generate_memoryx(inputs);

    std::fs::write(out_dir.join("linker_sections.rs"), &outputs.linker_sections).unwrap();
    std::fs::write(out_dir.join("memory.x"), &outputs.memoryx).unwrap();
}

fn generate_memoryx(inputs: &Inputs) -> Outputs {
    let memory = ld_memory::Memory::new();

    let mut memory = match inputs.layout_kind {
        LayoutKind::Direct { .. } => layout_default(inputs, memory),
        LayoutKind::Bootloader { .. } | LayoutKind::ApplicationPartition { .. } => {
            layout_embassy_boot(inputs, memory)
        }
    };

    let ram_section =
        MemorySection::new("RAM", inputs.ram.start_address, inputs.ram.size).attrs("rwx");

    memory = memory.add_section(ram_section);

    memory = handle_extra_sections(inputs, memory);
    memory = handle_reserve_bytes(inputs, memory);

    let linker_sections = create_section_range_constants(inputs, &memory);

    let mut memoryx = memory.to_ldmemory();

    // get & add filenames to include in memory.x
    handle_ld_includes(inputs, &mut memoryx);

    Outputs {
        memoryx,
        linker_sections,
    }
}

/// Builds a `String` with Rust constants for each section in `memory`.
fn create_section_range_constants(inputs: &Inputs, memory: &ld_memory::Memory) -> String {
    // So previously we've renamed these sections to `FLASH` (see `fix_linker_name()`).
    // For exporting, having the previous names actually makes more sense so the section ranges
    // have distinct and consistent names, so we reverse the renaming here before generating the
    // range constants.
    fn fix_section_name<'n>(inputs: &Inputs, name: &'n str) -> &'n str {
        if name == "FLASH" {
            return match inputs.layout_kind {
                LayoutKind::Direct {} => name,
                LayoutKind::Bootloader { .. } => "BOOTLOADER",
                LayoutKind::ApplicationPartition { .. } => "ACTIVE",
            };
        }
        name
    }

    use std::fmt::Write as _;
    let mut s = String::new();
    for section in memory.sections() {
        let (name, from, to) = (
            fix_section_name(inputs, section.get_name()),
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
fn layout_default(inputs: &Inputs, memory: ld_memory::Memory) -> ld_memory::Memory {
    let section = MemorySection::new("FLASH", inputs.nvm.start_address, inputs.nvm.total_size);
    memory.add_section(section)
}

/// Configures the embassy-boot compatible layout.
#[allow(
    clippy::missing_panics_doc,
    reason = "constant names are always correct"
)]
#[allow(unused, reason = "use depending on features")]
fn layout_embassy_boot(inputs: &Inputs, mut memory: ld_memory::Memory) -> ld_memory::Memory {
    fn set_section_name(section: &MemorySection, name: String) -> MemorySection {
        MemorySection::new(name, section.get_origin(), section.get_length())
    }

    fn fix_linker_name(inputs: &Inputs, section: MemorySection) -> MemorySection {
        // Here, after creating the sections with distinct `BOOTLOADER` and `APPLICATION` as names,
        // we rename the one actually used back to `FLASH`, as that is what the linker script
        // expects.
        // Also see `fix_section_name()`.
        match inputs.layout_kind {
            LayoutKind::Direct {} => {}
            LayoutKind::Bootloader { .. } => {
                if section.get_name() == "BOOTLOADER" {
                    return set_section_name(&section, String::from("FLASH"));
                }
            }
            LayoutKind::ApplicationPartition { .. } => {
                if section.get_name() == "ACTIVE" {
                    return set_section_name(&section, String::from("FLASH"));
                }
            }
        }
        section
    }

    // Going with a conservative default of `6` here, which fits embassy boot + logging.
    let bootloader_size_pages = match inputs.layout_kind {
        LayoutKind::Direct {} => unreachable!(),
        LayoutKind::Bootloader {
            bootloader_section_size_pages,
        }
        | LayoutKind::ApplicationPartition {
            bootloader_section_size_pages,
        } => bootloader_section_size_pages,
    }
    .unwrap_or(6);

    assert!(inputs.nvm.total_size.is_multiple_of(inputs.nvm.page_size));

    let mut current_address: u64 = inputs.nvm.start_address;
    let mut pages_left: u64 = inputs.nvm.total_size.div_euclid(inputs.nvm.page_size);

    let bootloader_section_length = bootloader_size_pages * inputs.nvm.page_size;
    memory = memory.add_section(fix_linker_name(
        inputs,
        MemorySection::new("BOOTLOADER", current_address, bootloader_section_length),
    ));
    current_address += bootloader_section_length;
    pages_left = pages_left.strict_sub(bootloader_size_pages);

    let bootloader_state_section_length = inputs.nvm.page_size;
    memory = memory.add_section(MemorySection::new(
        "BOOTLOADER_STATE",
        current_address,
        bootloader_state_section_length,
    ));
    current_address += bootloader_state_section_length;
    pages_left = pages_left.strict_sub(1);

    let active_section_page_count = pages_left.strict_sub(1).div_euclid(2);
    let active_section_length = active_section_page_count * inputs.nvm.page_size;
    let dfu_section_page_count = pages_left.div_ceil(2);
    let dfu_section_length = dfu_section_page_count * inputs.nvm.page_size;

    assert!(
        active_section_page_count > 0,
        "not enough pages to allocate the Active partition",
    );
    assert!(
        dfu_section_page_count > 0,
        "not enough pages to allocate the DFU partition",
    );

    // The bootloader requires the DFU partition to be (at least) one page larger than ACTIVE.
    assert_eq!(
        dfu_section_length,
        active_section_length + inputs.nvm.page_size
    );

    memory = memory.add_section(fix_linker_name(
        inputs,
        MemorySection::new("ACTIVE", current_address, active_section_length),
    ));
    current_address += active_section_length;
    pages_left = pages_left.strict_sub(active_section_page_count);

    memory = memory.add_section(MemorySection::new(
        "DFU",
        current_address,
        dfu_section_length,
    ));
    current_address += dfu_section_length;
    pages_left = pages_left.strict_sub(dfu_section_page_count);

    memory
}

/// Parses `CHIP_EXTRA_SECTIONS`.
/// # Panics
/// Panics on invalid format (as defined by `ld_memory::parse::parse_section()`).
fn handle_extra_sections(inputs: &Inputs, mut memory: ld_memory::Memory) -> ld_memory::Memory {
    if let Ok(value) = inputs.extra_sections.as_ref() {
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
fn handle_reserve_bytes(inputs: &Inputs, mut memory: ld_memory::Memory) -> ld_memory::Memory {
    if let Ok(value) = inputs.section_reserve_bytes.as_ref() {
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
fn handle_ld_includes(inputs: &Inputs, memory_content: &mut String) {
    use std::fmt::Write as _;
    if let Ok(value) = inputs.ld_includes.as_ref() {
        let split = value.split(',');
        for entry in split {
            if entry.is_empty() {
                continue;
            }
            write!(memory_content, "\nINCLUDE {entry}\n").unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use insta::assert_snapshot;

    use super::*;

    const KIBIBYTE: u64 = 1024;

    #[test]
    fn layout_stm32() {
        // STM32U083MC.
        let nvm = Nvm {
            total_size: 256 * KIBIBYTE,
            start_address: 0x08000000,
            page_size: 2048,
        };
        let ram = Ram {
            start_address: 0x20000000,
            size: 40 * KIBIBYTE,
        };

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Err(std::env::VarError::NotPresent),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::Direct {},
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _FLASH_start = 0x8000000;
        _FLASH_length = 0x40000;
        _RAM_start = 0x20000000;
        _RAM_length = 0xA000;

        MEMORY
        {
            FLASH : ORIGIN = 0x8000000, LENGTH = 0x40000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0xA000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const FLASH: core::ops::Range<u32> = 134217728..134479872;
        pub const RAM: core::ops::Range<u32> = 536870912..536911872;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Err(std::env::VarError::NotPresent),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::Bootloader {
                bootloader_section_size_pages: Some(5),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _FLASH_start = 0x8000000;
        _FLASH_length = 0x2800;
        _BOOTLOADER_STATE_start = 0x8002800;
        _BOOTLOADER_STATE_length = 0x800;
        _ACTIVE_start = 0x8003000;
        _ACTIVE_length = 0x1E000;
        _DFU_start = 0x8021000;
        _DFU_length = 0x1E800;
        _RAM_start = 0x20000000;
        _RAM_length = 0xA000;

        MEMORY
        {
            FLASH : ORIGIN = 0x8000000, LENGTH = 0x2800
            BOOTLOADER_STATE : ORIGIN = 0x8002800, LENGTH = 0x800
            ACTIVE : ORIGIN = 0x8003000, LENGTH = 0x1E000
            DFU : ORIGIN = 0x8021000, LENGTH = 0x1E800
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0xA000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const BOOTLOADER: core::ops::Range<u32> = 134217728..134227968;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 134227968..134230016;
        pub const ACTIVE: core::ops::Range<u32> = 134230016..134352896;
        pub const DFU: core::ops::Range<u32> = 134352896..134477824;
        pub const RAM: core::ops::Range<u32> = 536870912..536911872;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Err(std::env::VarError::NotPresent),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::ApplicationPartition {
                bootloader_section_size_pages: Some(5),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _BOOTLOADER_start = 0x8000000;
        _BOOTLOADER_length = 0x2800;
        _BOOTLOADER_STATE_start = 0x8002800;
        _BOOTLOADER_STATE_length = 0x800;
        _FLASH_start = 0x8003000;
        _FLASH_length = 0x1E000;
        _DFU_start = 0x8021000;
        _DFU_length = 0x1E800;
        _RAM_start = 0x20000000;
        _RAM_length = 0xA000;

        MEMORY
        {
            BOOTLOADER : ORIGIN = 0x8000000, LENGTH = 0x2800
            BOOTLOADER_STATE : ORIGIN = 0x8002800, LENGTH = 0x800
            FLASH : ORIGIN = 0x8003000, LENGTH = 0x1E000
            DFU : ORIGIN = 0x8021000, LENGTH = 0x1E800
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0xA000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const BOOTLOADER: core::ops::Range<u32> = 134217728..134227968;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 134227968..134230016;
        pub const ACTIVE: core::ops::Range<u32> = 134230016..134352896;
        pub const DFU: core::ops::Range<u32> = 134352896..134477824;
        pub const RAM: core::ops::Range<u32> = 536870912..536911872;
        ");
    }

    #[test]
    fn layout_rpi_pico_rp2040() {
        let nvm = Nvm {
            total_size: 2048 * KIBIBYTE,
            start_address: 0x10000000,
            page_size: 4096,
        };
        let ram = Ram {
            start_address: 0x20000000,
            size: 256 * KIBIBYTE,
        };

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Ok(String::from("SRAM4:0x20040000:4096,SRAM5:0x20041000:4096")),
            section_reserve_bytes: Ok(String::from("FLASH:BOOT2:256")),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::Direct {},
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _BOOT2_start = 0x10000000;
        _BOOT2_length = 0x100;
        _FLASH_start = 0x10000100;
        _FLASH_length = 0x1FFF00;
        _RAM_start = 0x20000000;
        _RAM_length = 0x40000;
        _SRAM4_start = 0x20040000;
        _SRAM4_length = 0x1000;
        _SRAM5_start = 0x20041000;
        _SRAM5_length = 0x1000;

        MEMORY
        {
            BOOT2 : ORIGIN = 0x10000000, LENGTH = 0x100
            FLASH : ORIGIN = 0x10000100, LENGTH = 0x1FFF00
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x40000
            SRAM4 : ORIGIN = 0x20040000, LENGTH = 0x1000
            SRAM5 : ORIGIN = 0x20041000, LENGTH = 0x1000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const BOOT2: core::ops::Range<u32> = 268435456..268435712;
        pub const FLASH: core::ops::Range<u32> = 268435712..270532608;
        pub const RAM: core::ops::Range<u32> = 536870912..537133056;
        pub const SRAM4: core::ops::Range<u32> = 537133056..537137152;
        pub const SRAM5: core::ops::Range<u32> = 537137152..537141248;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Ok(String::from("SRAM4:0x20040000:4096,SRAM5:0x20041000:4096")),
            section_reserve_bytes: Ok(String::from("FLASH:BOOT2:256")),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::Bootloader {
                bootloader_section_size_pages: Some(4),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _BOOT2_start = 0x10000000;
        _BOOT2_length = 0x100;
        _FLASH_start = 0x10000100;
        _FLASH_length = 0x3F00;
        _BOOTLOADER_STATE_start = 0x10004000;
        _BOOTLOADER_STATE_length = 0x1000;
        _ACTIVE_start = 0x10005000;
        _ACTIVE_length = 0xFD000;
        _DFU_start = 0x10102000;
        _DFU_length = 0xFE000;
        _RAM_start = 0x20000000;
        _RAM_length = 0x40000;
        _SRAM4_start = 0x20040000;
        _SRAM4_length = 0x1000;
        _SRAM5_start = 0x20041000;
        _SRAM5_length = 0x1000;

        MEMORY
        {
            BOOT2 : ORIGIN = 0x10000000, LENGTH = 0x100
            FLASH : ORIGIN = 0x10000100, LENGTH = 0x3F00
            BOOTLOADER_STATE : ORIGIN = 0x10004000, LENGTH = 0x1000
            ACTIVE : ORIGIN = 0x10005000, LENGTH = 0xFD000
            DFU : ORIGIN = 0x10102000, LENGTH = 0xFE000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x40000
            SRAM4 : ORIGIN = 0x20040000, LENGTH = 0x1000
            SRAM5 : ORIGIN = 0x20041000, LENGTH = 0x1000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const BOOT2: core::ops::Range<u32> = 268435456..268435712;
        pub const BOOTLOADER: core::ops::Range<u32> = 268435712..268451840;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 268451840..268455936;
        pub const ACTIVE: core::ops::Range<u32> = 268455936..269492224;
        pub const DFU: core::ops::Range<u32> = 269492224..270532608;
        pub const RAM: core::ops::Range<u32> = 536870912..537133056;
        pub const SRAM4: core::ops::Range<u32> = 537133056..537137152;
        pub const SRAM5: core::ops::Range<u32> = 537137152..537141248;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Ok(String::from("SRAM4:0x20040000:4096,SRAM5:0x20041000:4096")),
            section_reserve_bytes: Ok(String::from("FLASH:BOOT2:256")),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::ApplicationPartition {
                bootloader_section_size_pages: Some(4),
            },
        };
        let outputs = generate_memoryx(&inputs);

        // TODO: `BOOT2` must always come first in the NVM.
        assert_snapshot!(outputs.memoryx, @"
        _BOOTLOADER_start = 0x10000000;
        _BOOTLOADER_length = 0x4000;
        _BOOTLOADER_STATE_start = 0x10004000;
        _BOOTLOADER_STATE_length = 0x1000;
        _BOOT2_start = 0x10005000;
        _BOOT2_length = 0x100;
        _FLASH_start = 0x10005100;
        _FLASH_length = 0xFCF00;
        _DFU_start = 0x10102000;
        _DFU_length = 0xFE000;
        _RAM_start = 0x20000000;
        _RAM_length = 0x40000;
        _SRAM4_start = 0x20040000;
        _SRAM4_length = 0x1000;
        _SRAM5_start = 0x20041000;
        _SRAM5_length = 0x1000;

        MEMORY
        {
            BOOTLOADER : ORIGIN = 0x10000000, LENGTH = 0x4000
            BOOTLOADER_STATE : ORIGIN = 0x10004000, LENGTH = 0x1000
            BOOT2 : ORIGIN = 0x10005000, LENGTH = 0x100
            FLASH : ORIGIN = 0x10005100, LENGTH = 0xFCF00
            DFU : ORIGIN = 0x10102000, LENGTH = 0xFE000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x40000
            SRAM4 : ORIGIN = 0x20040000, LENGTH = 0x1000
            SRAM5 : ORIGIN = 0x20041000, LENGTH = 0x1000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const BOOTLOADER: core::ops::Range<u32> = 268435456..268451840;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 268451840..268455936;
        pub const BOOT2: core::ops::Range<u32> = 268455936..268456192;
        pub const ACTIVE: core::ops::Range<u32> = 268456192..269492224;
        pub const DFU: core::ops::Range<u32> = 269492224..270532608;
        pub const RAM: core::ops::Range<u32> = 536870912..537133056;
        pub const SRAM4: core::ops::Range<u32> = 537133056..537137152;
        pub const SRAM5: core::ops::Range<u32> = 537137152..537141248;
        ");
    }

    #[test]
    fn layout_rpi_pico2_rp2350() {
        let nvm = Nvm {
            total_size: 4096 * KIBIBYTE,
            start_address: 0x10000000,
            page_size: 4096,
        };
        let ram = Ram {
            start_address: 0x20000000,
            size: 512 * KIBIBYTE,
        };

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Ok(String::from("SRAM4:0x20080000:4096,SRAM5:0x20081000:4096")),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Ok(String::from("memory-rp235xa.x")),
            layout_kind: LayoutKind::Direct {},
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _FLASH_start = 0x10000000;
        _FLASH_length = 0x400000;
        _RAM_start = 0x20000000;
        _RAM_length = 0x80000;
        _SRAM4_start = 0x20080000;
        _SRAM4_length = 0x1000;
        _SRAM5_start = 0x20081000;
        _SRAM5_length = 0x1000;

        MEMORY
        {
            FLASH : ORIGIN = 0x10000000, LENGTH = 0x400000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x80000
            SRAM4 : ORIGIN = 0x20080000, LENGTH = 0x1000
            SRAM5 : ORIGIN = 0x20081000, LENGTH = 0x1000
        }

        INCLUDE memory-rp235xa.x
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const FLASH: core::ops::Range<u32> = 268435456..272629760;
        pub const RAM: core::ops::Range<u32> = 536870912..537395200;
        pub const SRAM4: core::ops::Range<u32> = 537395200..537399296;
        pub const SRAM5: core::ops::Range<u32> = 537399296..537403392;
        ");
    }

    #[test]
    fn layout_nrf52840() {
        let nvm = Nvm {
            total_size: 1024 * KIBIBYTE,
            start_address: 0x0,
            page_size: 4096,
        };
        let ram = Ram {
            start_address: 0x20000000,
            size: 256 * KIBIBYTE,
        };

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Err(std::env::VarError::NotPresent),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::Direct {},
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _FLASH_start = 0x0;
        _FLASH_length = 0x100000;
        _RAM_start = 0x20000000;
        _RAM_length = 0x40000;

        MEMORY
        {
            FLASH : ORIGIN = 0x0, LENGTH = 0x100000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x40000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const FLASH: core::ops::Range<u32> = 0..1048576;
        pub const RAM: core::ops::Range<u32> = 536870912..537133056;
        ");
    }

    #[test]
    fn layout_nrf9160_with_modem() {
        let nvm = Nvm {
            total_size: 1024 * KIBIBYTE,
            start_address: 0x0,
            page_size: 4096,
        };
        let ram = Ram {
            start_address: 0x20000000,
            size: 256 * KIBIBYTE,
        };

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Err(std::env::VarError::NotPresent),
            section_reserve_bytes: Ok(String::from("RAM:MODEM:32768")),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::Direct {},
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _FLASH_start = 0x0;
        _FLASH_length = 0x100000;
        _MODEM_start = 0x20000000;
        _MODEM_length = 0x8000;
        _RAM_start = 0x20008000;
        _RAM_length = 0x38000;

        MEMORY
        {
            FLASH : ORIGIN = 0x0, LENGTH = 0x100000
            MODEM (rwx): ORIGIN = 0x20000000, LENGTH = 0x8000
            RAM (rwx): ORIGIN = 0x20008000, LENGTH = 0x38000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const FLASH: core::ops::Range<u32> = 0..1048576;
        pub const MODEM: core::ops::Range<u32> = 536870912..536903680;
        pub const RAM: core::ops::Range<u32> = 536903680..537133056;
        ");
    }
}
