use std::path::PathBuf;

use ariel_os_buildutils::env_var_and_rerun_if_changed;

use crate::Nvm;

pub struct Inputs {
    pub nvm: Nvm,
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
    use esp_idf_part::{AppType, DataType, Flags, Partition, PartitionTable, SubType, Type};

    // Includes the bootloader and partition table.
    // [2] uses this total number on all esp chips.
    const ESP_NVM_RESERVED_BYTES: u64 = 0x9000;

    let nvm_page_size: u32 = inputs.nvm.page_size.try_into().unwrap();
    let nvm_total_size: u32 = inputs.nvm.total_size.try_into().unwrap();
    let nvm_start_address: u32 = inputs.nvm.start_address.try_into().unwrap();
    let nvm_end = nvm_start_address + nvm_total_size;

    let mut nvm = inputs.nvm;

    // apply esp-idf default bootloader & partition table gap
    nvm.start_address += ESP_NVM_RESERVED_BYTES;
    nvm.total_size -= ESP_NVM_RESERVED_BYTES;

    let mut partitions = Vec::new();

    let partition_length = 0x6000;
    partitions.push(Partition::new(
        "nvs",
        Type::Data,
        SubType::Data(DataType::Nvs),
        u32::try_from(nvm.start_address).unwrap(),
        partition_length,
        Flags::empty(),
    ));

    // [1] indicates that phy_init partition is optional, from a search in its codebase, esp-hal
    // does not read from this partition, serving phy_init data to the modem happens with [`set_phy_calibration_data`](https://github.com/esp-rs/esp-hal/blob/347003de8a48320bb7724f53045be3afa9204411/esp-radio/src/lib.rs#L393).
    // Add it back after the "nvs" partition if it's needed.

    // The alignment needs to be 0x10000, see [1].
    // We believe this is due to NVS MMU limitations.
    let partition_offset = 0x10000;
    let partition_length = nvm_end.strict_sub(partition_offset);

    assert!(partition_length.is_multiple_of(nvm_page_size));

    partitions.push(Partition::new(
        "factory",
        Type::App,
        SubType::App(AppType::Factory),
        partition_offset,
        partition_length,
        Flags::empty(),
    ));

    let partition_table = PartitionTable::new(partitions);

    partition_table.to_csv().unwrap()
}

#[cfg(test)]
mod tests {
    use insta::assert_snapshot;

    use super::*;

    const KIBIBYTE: u64 = 1024;

    #[test]
    fn partition_table_esp32_s3_wroom_1() {
        let nvm = Nvm {
            total_size: 4096 * KIBIBYTE,
            start_address: 0x0,
            page_size: 4096,
        };

        let inputs = Inputs { nvm };

        let partition_table = generate_partition_table(&inputs);

        assert_snapshot!(partition_table, @"
        # ESP-IDF Partition Table
        # Name,Type,SubType,Offset,Size,Flags
        nvs,data,nvs,0x9000,0x6000,
        factory,app,factory,0x10000,0x3f0000,
        ");
    }
}
