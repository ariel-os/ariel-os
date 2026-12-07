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
