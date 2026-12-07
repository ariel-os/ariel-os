pub mod helpers;

#[cfg(feature = "memory-x")]
pub mod linker_script;

#[cfg(feature = "esp-partition")]
pub mod partition_table;

use crate::helpers::u64_from_env;

/// Struct holding Non Volatile Memory info.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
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
    #[must_use]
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
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Ram {
    pub start_address: u64,
    pub size: u64,
}

impl Ram {
    /// Get RAM info from environment variables.
    /// # Panics
    /// Panics on invalid or missing `CHIP_RAM_*` values.
    #[must_use]
    pub fn from_env() -> Ram {
        let start_address = u64_from_env("CHIP_RAM_START_ADDRESS");
        let size = u64_from_env("CHIP_RAM_SIZE_BYTES");
        Ram {
            start_address,
            size,
        }
    }
}
