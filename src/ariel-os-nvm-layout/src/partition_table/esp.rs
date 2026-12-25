//! # ESP partition table generation
//!
//! For reference, this is based on:
//! [1] <https://docs.espressif.com/projects/esp-idf/en/v6.1/esp32c3/api-guides/partition-tables.html#offset-size/>
//! [2] <https://github.com/esp-rs/espflash/blob/1ada950954af4556fb29ceb9f5b5edf11d7f2e8a/espflash/src/image_format/idf.rs#L796-L824/>.

use std::path::PathBuf;

use ariel_os_buildutils::env_var_and_rerun_if_changed;
use esp_idf_part::{AppType, DataType, Flags, Partition, PartitionTable, SubType, Type};

use crate::Nvm;

// The alignment needs to be 0x10000, see [1].
// We believe this is due to NVS MMU limitations.
const APP_ALIGNMENT_SIZE: u32 = 0x10000;

pub struct Inputs {
    pub layout_kind: LayoutKind,
    pub nvm: Nvm,
}

pub enum LayoutKind {
    /// Using bootloader and a factory partition without Ota partitions.
    Single,
    /// Using bootloader, with two Ota partitions. Support device updates.
    DualOta,
}

/// Generate the esp32 partition table.
///
/// This is the esp-idf default bootloader setup.
///
/// # Panics
/// Panics if called outside of a known laze context.
#[cfg(feature = "esp-partition")]
pub fn gen_esp_partition_table(inputs: &Inputs) {
    let partition_table = generate_partition_table(inputs);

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

#[expect(clippy::missing_panics_doc)]
fn generate_partition_table(inputs: &Inputs) -> String {
    // Starts right after the bootloader, this is the default value and is also used by [2].
    const PARTITION_TABLE_OFFSET: u32 = 0x8000;
    // This is a constant documented in [1].
    const PARTITION_TABLE_SIZE: u32 = 0x1000;

    // Includes the bootloader and partition table.
    // [2] uses this total number (0x9000) on all esp chips.
    const HIDDEN_PARTITIONS_OFFSET: u32 = PARTITION_TABLE_OFFSET + PARTITION_TABLE_SIZE;

    let nvm_page_size: u32 = inputs.nvm.page_size.try_into().unwrap();
    let nvm_total_size: u32 = inputs.nvm.total_size.try_into().unwrap();
    let nvm_start_address: u32 = inputs.nvm.start_address.try_into().unwrap();
    let nvm_end = nvm_start_address + nvm_total_size;

    let mut current_offset: u32 = nvm_start_address + HIDDEN_PARTITIONS_OFFSET;

    let mut partitions = Vec::new();

    // Workaround for <https://github.com/esp-rs/espflash/pull/1107>:
    // `espflash` v4.7.0 and probe-rs v0.32.0 always flash the partition table right before the
    // first partition, instead of at the location expected by the ESP-IDF bootloader.
    // Introducing a zero-length partition forces the location of the partition table.
    // This partition is not needed as soon as another partition is added at the same location.
    if matches!(inputs.layout_kind, LayoutKind::Single) {
        let partition_length = 0x0;
        partitions.push(Partition::new(
            "dummy",
            Type::Data,
            SubType::Data(DataType::Undefined),
            current_offset,
            partition_length,
            Flags::empty(),
        ));
        current_offset += partition_length;
    }

    // This is where the "nvs" partition would go if it is needed.
    // Currently it is not used by esp-hal and it's usage is disabled in [esp-radio](https://github.com/esp-rs/esp-hal/blob/347003de8a48320bb7724f53045be3afa9204411/esp-radio/src/wifi/mod.rs#L2242).

    // [1] indicates that phy_init partition is optional, from a search in its codebase, esp-hal
    // does not read from this partition, serving phy_init data to the modem happens with [`set_phy_calibration_data`](https://github.com/esp-rs/esp-hal/blob/347003de8a48320bb7724f53045be3afa9204411/esp-radio/src/lib.rs#L393).
    // Add it back after the "nvs" partition if it's needed.

    // This is where the persistent storage partition would be allocated.

    let mut app_partitions = match inputs.layout_kind {
        LayoutKind::Single => layout_single(current_offset, nvm_end, nvm_page_size),
        LayoutKind::DualOta => layout_dual_ota(current_offset, nvm_end, nvm_page_size),
    };

    partitions.append(&mut app_partitions);

    let partition_table = PartitionTable::new(partitions);

    partition_table.to_csv()
}

/// Single application slot layout, using the factory partition type.
///
/// # Panics
///
/// If the partition end is after the end of the NVM.
fn layout_single(current_offset: u32, nvm_end: u32, nvm_page_size: u32) -> Vec<Partition> {
    let mut partitions = Vec::new();

    let factory_partition_offset = current_offset.next_multiple_of(APP_ALIGNMENT_SIZE);

    let factory_partition_size: u32 = nvm_end.strict_sub(factory_partition_offset);

    assert!(factory_partition_size.is_multiple_of(nvm_page_size));

    partitions.push(Partition::new(
        "factory",
        Type::App,
        SubType::App(AppType::Factory),
        factory_partition_offset,
        factory_partition_size,
        Flags::empty(),
    ));

    assert!(
        factory_partition_offset + factory_partition_size <= nvm_end,
        "factory partition exceeds NVM space."
    );

    partitions
}

/// Dual OTA partition setup, to support device updates.
///
/// # Panics
///
/// If the partition end is after the end of the NVM.
// See https://docs.espressif.com/projects/esp-idf/en/latest/esp32/api-reference/system/ota.html.
// Not using "factory" partition so this is more in line with the embassy boot a/b setup.
fn layout_dual_ota(mut current_offset: u32, nvm_end: u32, nvm_page_size: u32) -> Vec<Partition> {
    let mut partitions = Vec::new();

    // The OTA data partition must be 2 pages: https://docs.espressif.com/projects/esp-idf/en/v6.1/esp32c3/api-reference/system/ota.html#ota-data-partition .
    let ota_data_size = 2 * nvm_page_size;

    partitions.push(Partition::new(
        "otadata",
        Type::Data,
        SubType::Data(DataType::Ota),
        current_offset,
        ota_data_size,
        Flags::empty(),
    ));
    current_offset += ota_data_size;

    // Get to alignment
    current_offset = current_offset.next_multiple_of(APP_ALIGNMENT_SIZE);
    let space_left = nvm_end.strict_sub(current_offset);

    // Cut the remaining space in two halves that are a multiple of APP_ALIGNMENT_SIZE.
    // Application partitions can have a size aligned to the page size, but their start position
    // must be a multiple of APP_ALIGNMENT_SIZE.
    // To get partitions of equal size and to ensure that the start of the second partition can be
    // aligned to APP_ALIGNMENT_SIZE we need the size to be a multiple of APP_ALIGNMENT_SIZE.
    let ota_partition_chunk_count = space_left.div_euclid(2).div_euclid(APP_ALIGNMENT_SIZE);
    // This is equivalent to `((space_left / 2) / APP_ALIGNMENT_SIZE) * APP_ALIGNMENT_SIZE`
    let ota_partition_size = ota_partition_chunk_count * APP_ALIGNMENT_SIZE;

    assert!(ota_partition_size.is_multiple_of(nvm_page_size));

    partitions.push(Partition::new(
        "ota_0",
        Type::App,
        SubType::App(AppType::Ota_0),
        current_offset,
        ota_partition_size,
        Flags::empty(),
    ));

    current_offset += ota_partition_size;
    current_offset = current_offset.next_multiple_of(APP_ALIGNMENT_SIZE);

    partitions.push(Partition::new(
        "ota_1",
        Type::App,
        SubType::App(AppType::Ota_1),
        current_offset,
        ota_partition_size,
        Flags::empty(),
    ));
    current_offset += ota_partition_size;

    assert!(current_offset <= nvm_end);

    partitions
}

#[cfg(test)]
mod tests {
    use insta::assert_snapshot;

    use super::*;

    const KIBIBYTE: u64 = 1024;

    #[test]
    fn single_app_partition_table_esp32_s3_wroom_1() {
        let nvm = Nvm {
            total_size: 4096 * KIBIBYTE,
            start_address: 0x0,
            page_size: 4096,
        };

        let layout_kind = LayoutKind::Single;

        let inputs = Inputs { nvm, layout_kind };

        let partition_table = generate_partition_table(&inputs);

        assert_snapshot!(partition_table, @"
        # ESP-IDF Partition Table
        # Name,Type,SubType,Offset,Size,Flags
        dummy,data,undefined,0x9000,0x0,
        factory,app,factory,0x10000,0x3f0000,
        ");
    }

    #[test]
    fn dual_ota_partition_table_esp32_s3_wroom_1() {
        let nvm = Nvm {
            total_size: 4096 * KIBIBYTE,
            start_address: 0x0,
            page_size: 4096,
        };

        let layout_kind = LayoutKind::DualOta;

        let inputs = Inputs { nvm, layout_kind };

        let partition_table = generate_partition_table(&inputs);

        assert_snapshot!(partition_table, @"
        # ESP-IDF Partition Table
        # Name,Type,SubType,Offset,Size,Flags
        otadata,data,ota,0x9000,0x2000,
        ota_0,app,ota_0,0x10000,0x1f0000,
        ota_1,app,ota_1,0x200000,0x1f0000,
        ");
    }
}
