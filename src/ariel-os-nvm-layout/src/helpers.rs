use ariel_os_buildutils::env_var_and_rerun_if_changed;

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
#[must_use]
pub fn u64_from_env(key: &'static str) -> u64 {
    parse_dec_or_hex(
        &env_var_and_rerun_if_changed(key).unwrap_or_else(|_| panic!("{key} env var not set")),
    )
    .unwrap_or_else(|_| panic!("{key} is not a decimal or hex value"))
}

/// Get an u64 value (hex or dec) from env, if set and it parses correctly.
/// # Panics
/// Panics then `key` is in env but does not parse as `u64` in hex or decimal.
#[allow(unused, reason = "conditional compilation")]
#[must_use]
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
