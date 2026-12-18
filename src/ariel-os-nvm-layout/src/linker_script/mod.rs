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

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum LayoutKind {
    Direct {
        storage_pages: Option<u64>,
    },
    Bootloader {
        bootloader_section_size_pages: Option<u64>,
    },
    ApplicationPartition {
        bootloader_section_size_pages: Option<u64>,
        storage_pages: Option<u64>,
    },
}

impl LayoutKind {
    fn storage_pages(self) -> Option<u64> {
        match self {
            Self::Bootloader { .. } => None,
            Self::Direct { storage_pages, .. }
            | Self::ApplicationPartition { storage_pages, .. } => storage_pages,
        }
    }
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

#[expect(clippy::missing_panics_doc)]
fn generate_memoryx(inputs: &Inputs) -> Outputs {
    let mut memory = ld_memory::Memory::new();

    assert!(inputs.nvm.total_size.is_multiple_of(inputs.nvm.page_size));

    let mut pages_left: u64 = inputs.nvm.total_size.div_euclid(inputs.nvm.page_size);

    // Add the storage partition at the end of the NVM.
    if let Some(storage_pages) = inputs.layout_kind.storage_pages() {
        let storage_size = storage_pages * inputs.nvm.page_size;
        let storage_start =
            (inputs.nvm.start_address + inputs.nvm.total_size).strict_sub(storage_size);

        let section = MemorySection::new("STORAGE", storage_start, storage_size);
        memory = memory.add_section(section);
        pages_left = pages_left.strict_sub(storage_pages);
    }

    assert!(pages_left > 0, "space should be left for the application");

    let mut memory = match inputs.layout_kind {
        LayoutKind::Direct { .. } => layout_default(inputs, memory, pages_left),
        LayoutKind::Bootloader { .. } | LayoutKind::ApplicationPartition { .. } => {
            layout_embassy_boot(inputs, memory, pages_left)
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
                LayoutKind::Direct { .. } => name,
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
        let _ = writeln!(
            s,
            "pub const {name}: core::ops::Range<u32> = {from:#x}..{to:#x};"
        );
    }
    s
}

/// Configures the default (no bootloader, all flash for application) layout.
#[allow(clippy::missing_panics_doc, reason = "constant name is always correct")]
#[allow(unused, reason = "use depending on features")]
fn layout_default(
    inputs: &Inputs,
    mut memory: ld_memory::Memory,
    pages_left: u64,
) -> ld_memory::Memory {
    let section = MemorySection::new(
        "FLASH",
        inputs.nvm.start_address,
        pages_left * inputs.nvm.page_size,
    );
    memory = memory.add_section(section);

    memory
}

/// Configures the embassy-boot compatible layout.
#[allow(
    clippy::missing_panics_doc,
    reason = "constant names are always correct"
)]
#[allow(unused, reason = "use depending on features")]
fn layout_embassy_boot(
    inputs: &Inputs,
    mut memory: ld_memory::Memory,
    mut pages_left: u64,
) -> ld_memory::Memory {
    fn set_section_name(section: &MemorySection, name: String) -> MemorySection {
        MemorySection::new(name, section.get_origin(), section.get_length())
    }

    fn fix_linker_name(inputs: &Inputs, section: MemorySection) -> MemorySection {
        // Here, after creating the sections with distinct `BOOTLOADER` and `APPLICATION` as names,
        // we rename the one actually used back to `FLASH`, as that is what the linker script
        // expects.
        // Also see `fix_section_name()`.
        match inputs.layout_kind {
            LayoutKind::Direct { .. } => {}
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
        LayoutKind::Direct { .. } => unreachable!(),
        LayoutKind::Bootloader {
            bootloader_section_size_pages,
            ..
        }
        | LayoutKind::ApplicationPartition {
            bootloader_section_size_pages,
            ..
        } => bootloader_section_size_pages,
    }
    .unwrap_or(6);

    let mut current_address: u64 = inputs.nvm.start_address;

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
            layout_kind: LayoutKind::Direct {
                storage_pages: None,
            },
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
        pub const FLASH: core::ops::Range<u32> = 0x8000000..0x8040000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x2000a000;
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
        pub const BOOTLOADER: core::ops::Range<u32> = 0x8000000..0x8002800;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 0x8002800..0x8003000;
        pub const ACTIVE: core::ops::Range<u32> = 0x8003000..0x8021000;
        pub const DFU: core::ops::Range<u32> = 0x8021000..0x803f800;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x2000a000;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Err(std::env::VarError::NotPresent),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::ApplicationPartition {
                bootloader_section_size_pages: Some(5),
                storage_pages: None,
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
        pub const BOOTLOADER: core::ops::Range<u32> = 0x8000000..0x8002800;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 0x8002800..0x8003000;
        pub const ACTIVE: core::ops::Range<u32> = 0x8003000..0x8021000;
        pub const DFU: core::ops::Range<u32> = 0x8021000..0x803f800;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x2000a000;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Err(std::env::VarError::NotPresent),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::Direct {
                storage_pages: Some(2),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _STORAGE_start = 0x803F000;
        _STORAGE_length = 0x1000;
        _FLASH_start = 0x8000000;
        _FLASH_length = 0x3F000;
        _RAM_start = 0x20000000;
        _RAM_length = 0xA000;

        MEMORY
        {
            STORAGE : ORIGIN = 0x803F000, LENGTH = 0x1000
            FLASH : ORIGIN = 0x8000000, LENGTH = 0x3F000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0xA000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const STORAGE: core::ops::Range<u32> = 0x803f000..0x8040000;
        pub const FLASH: core::ops::Range<u32> = 0x8000000..0x803f000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x2000a000;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Err(std::env::VarError::NotPresent),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::ApplicationPartition {
                bootloader_section_size_pages: Some(5),
                storage_pages: Some(2),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _STORAGE_start = 0x803F000;
        _STORAGE_length = 0x1000;
        _BOOTLOADER_start = 0x8000000;
        _BOOTLOADER_length = 0x2800;
        _BOOTLOADER_STATE_start = 0x8002800;
        _BOOTLOADER_STATE_length = 0x800;
        _FLASH_start = 0x8003000;
        _FLASH_length = 0x1D800;
        _DFU_start = 0x8020800;
        _DFU_length = 0x1E000;
        _RAM_start = 0x20000000;
        _RAM_length = 0xA000;

        MEMORY
        {
            STORAGE : ORIGIN = 0x803F000, LENGTH = 0x1000
            BOOTLOADER : ORIGIN = 0x8000000, LENGTH = 0x2800
            BOOTLOADER_STATE : ORIGIN = 0x8002800, LENGTH = 0x800
            FLASH : ORIGIN = 0x8003000, LENGTH = 0x1D800
            DFU : ORIGIN = 0x8020800, LENGTH = 0x1E000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0xA000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const STORAGE: core::ops::Range<u32> = 0x803f000..0x8040000;
        pub const BOOTLOADER: core::ops::Range<u32> = 0x8000000..0x8002800;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 0x8002800..0x8003000;
        pub const ACTIVE: core::ops::Range<u32> = 0x8003000..0x8020800;
        pub const DFU: core::ops::Range<u32> = 0x8020800..0x803e800;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x2000a000;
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
            layout_kind: LayoutKind::Direct {
                storage_pages: None,
            },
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
        pub const BOOT2: core::ops::Range<u32> = 0x10000000..0x10000100;
        pub const FLASH: core::ops::Range<u32> = 0x10000100..0x10200000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x20040000;
        pub const SRAM4: core::ops::Range<u32> = 0x20040000..0x20041000;
        pub const SRAM5: core::ops::Range<u32> = 0x20041000..0x20042000;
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
        pub const BOOT2: core::ops::Range<u32> = 0x10000000..0x10000100;
        pub const BOOTLOADER: core::ops::Range<u32> = 0x10000100..0x10004000;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 0x10004000..0x10005000;
        pub const ACTIVE: core::ops::Range<u32> = 0x10005000..0x10102000;
        pub const DFU: core::ops::Range<u32> = 0x10102000..0x10200000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x20040000;
        pub const SRAM4: core::ops::Range<u32> = 0x20040000..0x20041000;
        pub const SRAM5: core::ops::Range<u32> = 0x20041000..0x20042000;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Ok(String::from("SRAM4:0x20040000:4096,SRAM5:0x20041000:4096")),
            // No `boot2` inside the application when used as payload.
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::ApplicationPartition {
                bootloader_section_size_pages: Some(4),
                storage_pages: None,
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _BOOTLOADER_start = 0x10000000;
        _BOOTLOADER_length = 0x4000;
        _BOOTLOADER_STATE_start = 0x10004000;
        _BOOTLOADER_STATE_length = 0x1000;
        _FLASH_start = 0x10005000;
        _FLASH_length = 0xFD000;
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
            FLASH : ORIGIN = 0x10005000, LENGTH = 0xFD000
            DFU : ORIGIN = 0x10102000, LENGTH = 0xFE000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x40000
            SRAM4 : ORIGIN = 0x20040000, LENGTH = 0x1000
            SRAM5 : ORIGIN = 0x20041000, LENGTH = 0x1000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const BOOTLOADER: core::ops::Range<u32> = 0x10000000..0x10004000;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 0x10004000..0x10005000;
        pub const ACTIVE: core::ops::Range<u32> = 0x10005000..0x10102000;
        pub const DFU: core::ops::Range<u32> = 0x10102000..0x10200000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x20040000;
        pub const SRAM4: core::ops::Range<u32> = 0x20040000..0x20041000;
        pub const SRAM5: core::ops::Range<u32> = 0x20041000..0x20042000;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Ok(String::from("SRAM4:0x20040000:4096,SRAM5:0x20041000:4096")),
            section_reserve_bytes: Ok(String::from("FLASH:BOOT2:256")),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::Direct {
                storage_pages: Some(2),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _STORAGE_start = 0x101FE000;
        _STORAGE_length = 0x2000;
        _BOOT2_start = 0x10000000;
        _BOOT2_length = 0x100;
        _FLASH_start = 0x10000100;
        _FLASH_length = 0x1FDF00;
        _RAM_start = 0x20000000;
        _RAM_length = 0x40000;
        _SRAM4_start = 0x20040000;
        _SRAM4_length = 0x1000;
        _SRAM5_start = 0x20041000;
        _SRAM5_length = 0x1000;

        MEMORY
        {
            STORAGE : ORIGIN = 0x101FE000, LENGTH = 0x2000
            BOOT2 : ORIGIN = 0x10000000, LENGTH = 0x100
            FLASH : ORIGIN = 0x10000100, LENGTH = 0x1FDF00
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x40000
            SRAM4 : ORIGIN = 0x20040000, LENGTH = 0x1000
            SRAM5 : ORIGIN = 0x20041000, LENGTH = 0x1000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const STORAGE: core::ops::Range<u32> = 0x101fe000..0x10200000;
        pub const BOOT2: core::ops::Range<u32> = 0x10000000..0x10000100;
        pub const FLASH: core::ops::Range<u32> = 0x10000100..0x101fe000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x20040000;
        pub const SRAM4: core::ops::Range<u32> = 0x20040000..0x20041000;
        pub const SRAM5: core::ops::Range<u32> = 0x20041000..0x20042000;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Ok(String::from("SRAM4:0x20040000:4096,SRAM5:0x20041000:4096")),
            // No `boot2` inside the application when used as payload.
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::ApplicationPartition {
                bootloader_section_size_pages: Some(4),
                storage_pages: Some(2),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _STORAGE_start = 0x101FE000;
        _STORAGE_length = 0x2000;
        _BOOTLOADER_start = 0x10000000;
        _BOOTLOADER_length = 0x4000;
        _BOOTLOADER_STATE_start = 0x10004000;
        _BOOTLOADER_STATE_length = 0x1000;
        _FLASH_start = 0x10005000;
        _FLASH_length = 0xFC000;
        _DFU_start = 0x10101000;
        _DFU_length = 0xFD000;
        _RAM_start = 0x20000000;
        _RAM_length = 0x40000;
        _SRAM4_start = 0x20040000;
        _SRAM4_length = 0x1000;
        _SRAM5_start = 0x20041000;
        _SRAM5_length = 0x1000;

        MEMORY
        {
            STORAGE : ORIGIN = 0x101FE000, LENGTH = 0x2000
            BOOTLOADER : ORIGIN = 0x10000000, LENGTH = 0x4000
            BOOTLOADER_STATE : ORIGIN = 0x10004000, LENGTH = 0x1000
            FLASH : ORIGIN = 0x10005000, LENGTH = 0xFC000
            DFU : ORIGIN = 0x10101000, LENGTH = 0xFD000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x40000
            SRAM4 : ORIGIN = 0x20040000, LENGTH = 0x1000
            SRAM5 : ORIGIN = 0x20041000, LENGTH = 0x1000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const STORAGE: core::ops::Range<u32> = 0x101fe000..0x10200000;
        pub const BOOTLOADER: core::ops::Range<u32> = 0x10000000..0x10004000;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 0x10004000..0x10005000;
        pub const ACTIVE: core::ops::Range<u32> = 0x10005000..0x10101000;
        pub const DFU: core::ops::Range<u32> = 0x10101000..0x101fe000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x20040000;
        pub const SRAM4: core::ops::Range<u32> = 0x20040000..0x20041000;
        pub const SRAM5: core::ops::Range<u32> = 0x20041000..0x20042000;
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
            layout_kind: LayoutKind::Direct {
                storage_pages: None,
            },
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
        pub const FLASH: core::ops::Range<u32> = 0x10000000..0x10400000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x20080000;
        pub const SRAM4: core::ops::Range<u32> = 0x20080000..0x20081000;
        pub const SRAM5: core::ops::Range<u32> = 0x20081000..0x20082000;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Ok(String::from("SRAM4:0x20080000:4096,SRAM5:0x20081000:4096")),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Ok(String::from("memory-rp235xa.x")),
            layout_kind: LayoutKind::Direct {
                storage_pages: Some(2),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _STORAGE_start = 0x103FE000;
        _STORAGE_length = 0x2000;
        _FLASH_start = 0x10000000;
        _FLASH_length = 0x3FE000;
        _RAM_start = 0x20000000;
        _RAM_length = 0x80000;
        _SRAM4_start = 0x20080000;
        _SRAM4_length = 0x1000;
        _SRAM5_start = 0x20081000;
        _SRAM5_length = 0x1000;

        MEMORY
        {
            STORAGE : ORIGIN = 0x103FE000, LENGTH = 0x2000
            FLASH : ORIGIN = 0x10000000, LENGTH = 0x3FE000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x80000
            SRAM4 : ORIGIN = 0x20080000, LENGTH = 0x1000
            SRAM5 : ORIGIN = 0x20081000, LENGTH = 0x1000
        }

        INCLUDE memory-rp235xa.x
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const STORAGE: core::ops::Range<u32> = 0x103fe000..0x10400000;
        pub const FLASH: core::ops::Range<u32> = 0x10000000..0x103fe000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x20080000;
        pub const SRAM4: core::ops::Range<u32> = 0x20080000..0x20081000;
        pub const SRAM5: core::ops::Range<u32> = 0x20081000..0x20082000;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Ok(String::from("SRAM4:0x20080000:4096,SRAM5:0x20081000:4096")),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Ok(String::from("memory-rp235xa.x")),
            layout_kind: LayoutKind::ApplicationPartition {
                bootloader_section_size_pages: Some(4),
                storage_pages: Some(2),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _STORAGE_start = 0x103FE000;
        _STORAGE_length = 0x2000;
        _BOOTLOADER_start = 0x10000000;
        _BOOTLOADER_length = 0x4000;
        _BOOTLOADER_STATE_start = 0x10004000;
        _BOOTLOADER_STATE_length = 0x1000;
        _FLASH_start = 0x10005000;
        _FLASH_length = 0x1FC000;
        _DFU_start = 0x10201000;
        _DFU_length = 0x1FD000;
        _RAM_start = 0x20000000;
        _RAM_length = 0x80000;
        _SRAM4_start = 0x20080000;
        _SRAM4_length = 0x1000;
        _SRAM5_start = 0x20081000;
        _SRAM5_length = 0x1000;

        MEMORY
        {
            STORAGE : ORIGIN = 0x103FE000, LENGTH = 0x2000
            BOOTLOADER : ORIGIN = 0x10000000, LENGTH = 0x4000
            BOOTLOADER_STATE : ORIGIN = 0x10004000, LENGTH = 0x1000
            FLASH : ORIGIN = 0x10005000, LENGTH = 0x1FC000
            DFU : ORIGIN = 0x10201000, LENGTH = 0x1FD000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x80000
            SRAM4 : ORIGIN = 0x20080000, LENGTH = 0x1000
            SRAM5 : ORIGIN = 0x20081000, LENGTH = 0x1000
        }

        INCLUDE memory-rp235xa.x
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const STORAGE: core::ops::Range<u32> = 0x103fe000..0x10400000;
        pub const BOOTLOADER: core::ops::Range<u32> = 0x10000000..0x10004000;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 0x10004000..0x10005000;
        pub const ACTIVE: core::ops::Range<u32> = 0x10005000..0x10201000;
        pub const DFU: core::ops::Range<u32> = 0x10201000..0x103fe000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x20080000;
        pub const SRAM4: core::ops::Range<u32> = 0x20080000..0x20081000;
        pub const SRAM5: core::ops::Range<u32> = 0x20081000..0x20082000;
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
            layout_kind: LayoutKind::Direct {
                storage_pages: None,
            },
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
        pub const FLASH: core::ops::Range<u32> = 0x0..0x100000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x20040000;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Err(std::env::VarError::NotPresent),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::Direct {
                storage_pages: Some(2),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _STORAGE_start = 0xFE000;
        _STORAGE_length = 0x2000;
        _FLASH_start = 0x0;
        _FLASH_length = 0xFE000;
        _RAM_start = 0x20000000;
        _RAM_length = 0x40000;

        MEMORY
        {
            STORAGE : ORIGIN = 0xFE000, LENGTH = 0x2000
            FLASH : ORIGIN = 0x0, LENGTH = 0xFE000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x40000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const STORAGE: core::ops::Range<u32> = 0xfe000..0x100000;
        pub const FLASH: core::ops::Range<u32> = 0x0..0xfe000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x20040000;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Err(std::env::VarError::NotPresent),
            section_reserve_bytes: Err(std::env::VarError::NotPresent),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::ApplicationPartition {
                bootloader_section_size_pages: Some(4),
                storage_pages: Some(2),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _STORAGE_start = 0xFE000;
        _STORAGE_length = 0x2000;
        _BOOTLOADER_start = 0x0;
        _BOOTLOADER_length = 0x4000;
        _BOOTLOADER_STATE_start = 0x4000;
        _BOOTLOADER_STATE_length = 0x1000;
        _FLASH_start = 0x5000;
        _FLASH_length = 0x7C000;
        _DFU_start = 0x81000;
        _DFU_length = 0x7D000;
        _RAM_start = 0x20000000;
        _RAM_length = 0x40000;

        MEMORY
        {
            STORAGE : ORIGIN = 0xFE000, LENGTH = 0x2000
            BOOTLOADER : ORIGIN = 0x0, LENGTH = 0x4000
            BOOTLOADER_STATE : ORIGIN = 0x4000, LENGTH = 0x1000
            FLASH : ORIGIN = 0x5000, LENGTH = 0x7C000
            DFU : ORIGIN = 0x81000, LENGTH = 0x7D000
            RAM (rwx): ORIGIN = 0x20000000, LENGTH = 0x40000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const STORAGE: core::ops::Range<u32> = 0xfe000..0x100000;
        pub const BOOTLOADER: core::ops::Range<u32> = 0x0..0x4000;
        pub const BOOTLOADER_STATE: core::ops::Range<u32> = 0x4000..0x5000;
        pub const ACTIVE: core::ops::Range<u32> = 0x5000..0x81000;
        pub const DFU: core::ops::Range<u32> = 0x81000..0xfe000;
        pub const RAM: core::ops::Range<u32> = 0x20000000..0x20040000;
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
            layout_kind: LayoutKind::Direct {
                storage_pages: None,
            },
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
        pub const FLASH: core::ops::Range<u32> = 0x0..0x100000;
        pub const MODEM: core::ops::Range<u32> = 0x20000000..0x20008000;
        pub const RAM: core::ops::Range<u32> = 0x20008000..0x20040000;
        ");

        let inputs = Inputs {
            nvm,
            ram,
            extra_sections: Err(std::env::VarError::NotPresent),
            section_reserve_bytes: Ok(String::from("RAM:MODEM:32768")),
            ld_includes: Err(std::env::VarError::NotPresent),
            layout_kind: LayoutKind::Direct {
                storage_pages: Some(2),
            },
        };
        let outputs = generate_memoryx(&inputs);

        assert_snapshot!(outputs.memoryx, @"
        _STORAGE_start = 0xFE000;
        _STORAGE_length = 0x2000;
        _FLASH_start = 0x0;
        _FLASH_length = 0xFE000;
        _MODEM_start = 0x20000000;
        _MODEM_length = 0x8000;
        _RAM_start = 0x20008000;
        _RAM_length = 0x38000;

        MEMORY
        {
            STORAGE : ORIGIN = 0xFE000, LENGTH = 0x2000
            FLASH : ORIGIN = 0x0, LENGTH = 0xFE000
            MODEM (rwx): ORIGIN = 0x20000000, LENGTH = 0x8000
            RAM (rwx): ORIGIN = 0x20008000, LENGTH = 0x38000
        }
        ");
        assert_snapshot!(outputs.linker_sections, @"
        pub const STORAGE: core::ops::Range<u32> = 0xfe000..0x100000;
        pub const FLASH: core::ops::Range<u32> = 0x0..0xfe000;
        pub const MODEM: core::ops::Range<u32> = 0x20000000..0x20008000;
        pub const RAM: core::ops::Range<u32> = 0x20008000..0x20040000;
        ");
    }
}
