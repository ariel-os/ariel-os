pub use {const_panic, const_str};

macro_rules! define_env_with_default_macro {
    ($macro_name:ident, $output_type:ident, $output_type_name:literal) => {
        #[doc = concat!("Reads ",$output_type_name," at compile time from the given environment variable, with a default. \n")]
        /// Values prefixed by "0x" will be parsed as hexadecimal (removing the prefix).
        /// - The `$default` parameter allows to provide a fallback value for when the environment variable
        ///   is not found.
        /// - The `$doc` parameter allows to provide a documentation string for this tunable (see
        ///   [`str_from_env!`](str_from_env)).
        ///
        /// # Errors
        ///
        /// - Produces a compile-time error when [`option_env!`](option_env) does.
        #[doc = concat!("- Produces a compile-time error when the environment variable cannot be parsed into ",$output_type_name, ".")]
        #[macro_export]
        macro_rules! $macro_name {
            // $doc is currently unused
            // TODO: $$(,)? should be added to allow trailing commas if this gets re-exported
            // for users, but that requires the unstable `macro_metavar_expr` feature
            ($env_var:literal, $default:expr, $doc:literal) => {
                const {
                    if let Some(str_value) = option_env!($env_var) {
                        if let Ok(value) = $output_type::from_str_radix(str_value, 10) {
                            value
                        } else if let Some(stripped) = $crate::const_str::strip_prefix!(str_value, "0x")
                            && let Ok(value) = $output_type::from_str_radix(stripped, 16)
                        {
                            value
                        } else {
                            $crate::env::const_panic::concat_panic!(
                                "Could not parse environment variable `",
                                $env_var,
                                "=",
                                str_value,
                                "` as ",
                                $output_type_name,
                            );
                        }
                    } else {
                        $default
                    }
                }
            };
        }
    };
}

define_env_with_default_macro!(usize_from_env_or, usize, "a `usize`");

define_env_with_default_macro!(u8_from_env_or, u8, "a `u8`");
define_env_with_default_macro!(u16_from_env_or, u16, "a `u16`");
define_env_with_default_macro!(u32_from_env_or, u32, "a `u32`");
define_env_with_default_macro!(u64_from_env_or, u64, "a `u64`");

define_env_with_default_macro!(i8_from_env_or, i8, "an `i8`");
define_env_with_default_macro!(i16_from_env_or, i16, "an `i16`");
define_env_with_default_macro!(i32_from_env_or, i32, "an `i32`");
define_env_with_default_macro!(i64_from_env_or, i64, "an `i64`");

/// Reads a boolean at compile time from the given environment variable, with a default.
///
/// - The `$default` parameter allows to provide a fallback value for when the environment variable
///   is not found.
/// - The `$doc` parameter allows to provide a documentation string for this tunable (see
///   [`str_from_env!`](str_from_env)).
///
/// # Errors
///
/// - Produces a compile-time error when [`option_env!`](option_env) does.
/// - Produces a compile-time error when the environment variable cannot be parsed into a bool.
#[macro_export]
macro_rules! bool_from_env_or {
    // $doc is currently unused
    ($env_var:literal, $default:expr, $doc:literal $(,)?) => {
        const {
            if let Some(str_value) = option_env!($env_var) {
                // Manual implementation of `bool::from_str()` because it is not `const` yet.
                if $crate::const_str::equal!(str_value, "true") {
                    true
                } else if $crate::const_str::equal!(str_value, "false") {
                    false
                } else {
                    $crate::env::const_panic::concat_panic!(
                        "Could not parse environment variable `",
                        $env_var,
                        "=",
                        str_value,
                        "` as ",
                        "a bool",
                    );
                }
            } else {
                $default
            }
        }
    };
}

/// Reads a value at compile time from the given environment variable, with a default.
///
/// - The `$default` parameter allows to provide a fallback value for when the environment variable
///   is not found.
/// - The `$doc` parameter allows to provide a documentation string for this tunable (see
///   [`str_from_env!`](str_from_env)).
///
/// # Errors
///
/// Produces a compile-time error when [`option_env!`](option_env) does.
#[macro_export]
macro_rules! str_from_env_or {
    // $doc is currently unused
    ($env_var:literal, $default:expr, $doc:literal $(,)?) => {
        const {
            if let Some(str_value) = option_env!($env_var) {
                str_value
            } else {
                $default
            }
        }
    };
}

/// Reads a value at compile time from the given environment variable.
///
/// The `$doc` parameter allows to provide a documentation string for this tunable.
/// It should complete the following sentence: "This environment variable provides the `$doc`".
///
/// # Errors
///
/// - Produces a compile-time error if the environment variable is not found.
/// - Produces a compile-time error when [`option_env!`](option_env) does.
#[macro_export]
macro_rules! str_from_env {
    ($env_var:literal, $doc:literal $(,)?) => {
        const {
            if let Some(str_value) = option_env!($env_var) {
                str_value
            } else {
                $crate::env::const_panic::concat_panic!(
                    "`",
                    $env_var,
                    "` environment variable was expected to provide the ",
                    $doc,
                );
            }
        }
    };
}
#[expect(unused_imports, reason = "used for docs of str_from_env_or")]
pub(crate) use str_from_env;

macro_rules! define_env_macro {
    ($macro_name:ident, $output_type:ident, $output_type_name:literal) => {
        #[macro_export]
        macro_rules! $macro_name {
            ($env_var:literal, $doc:literal) => {
                const {
                    if let Some(str_value) = option_env!($env_var) {
                        if let Ok(value) = $output_type::from_str_radix(str_value, 10) {
                            value
                        } else if let Some(stripped) =
                            $crate::const_str::strip_prefix!(str_value, "0x")
                            && let Ok(value) = $output_type::from_str_radix(stripped, 16)
                        {
                            value
                        } else {
                            $crate::env::const_panic::concat_panic!(
                                "Could not parse environment variable `",
                                $env_var,
                                "=",
                                str_value,
                                "` as ",
                                $output_type_name,
                            );
                        }
                    } else {
                        $crate::env::const_panic::concat_panic!(
                            "`",
                            $env_var,
                            "` environment variable was expected to provide the ",
                            $doc,
                        );
                    }
                }
            };
        }
    };
}

define_env_macro!(u32_from_env, u32, "a u32");
define_env_macro!(usize_from_env, usize, "a usize");

/// Reads an IPv4 address at compile time from the given environment variable, produces an
/// [`Ipv4Addr`](core::net::Ipv4Addr).
///
/// The `$doc` parameter allows to provide a documentation string for this tunable (see
///   [`str_from_env!`](str_from_env)).
///
/// # Errors
///
/// - Produces a compile-time error if the environment variable is not found.
/// - Produces a compile-time error when [`option_env!`](option_env) does.
/// - Produces a compile-time error when the environment variable cannot be parsed into an IPv4
///   address.
#[macro_export]
macro_rules! ipv4_addr_from_env {
    // $doc is currently unused
    ($env_var:literal, $doc:literal $(,)?) => {
        const {
            if let Some(str_value) = option_env!($env_var) {
                $crate::const_str::ip_addr!(v4, str_value)
            } else {
                $crate::env::const_panic::concat_panic!(
                    "`",
                    $env_var,
                    "` environment variable was expected to provide the ",
                    $doc,
                );
            }
        }
    };
}

/// Reads an IPv4 address at compile time from the given environment variable, produces an
/// [`Ipv4Addr`](core::net::Ipv4Addr).
///
/// - The `$default` parameter allows to provide a fallback value for when the environment variable
///   is not found.
/// - The `$doc` parameter allows to provide a documentation string for this tunable (see
///   [`str_from_env!`](str_from_env)).
///
/// # Errors
///
/// - Produces a compile-time error when [`option_env!`](option_env) does.
/// - Produces a compile-time error when the environment variable cannot be parsed into an IPv4
///   address.
#[macro_export]
macro_rules! ipv4_addr_from_env_or {
    // $doc is currently unused
    ($env_var:literal, $default:literal, $doc:literal $(,)?) => {{
        const {
            let str_addr = if let Some(str_value) = option_env!($env_var) {
                str_value
            } else {
                $default
            };
            $crate::const_str::ip_addr!(v4, str_addr)
        }
    }};
}

/// Reads an IPv6 address at compile time from the given environment variable, produces an
/// [`Ipv6Addr`](core::net::Ipv6Addr).
///
/// The `$doc` parameter allows to provide a documentation string for this tunable (see
///   [`str_from_env!`](str_from_env)).
///
/// # Errors
///
/// - Produces a compile-time error if the environment variable is not found.
/// - Produces a compile-time error when [`option_env!`](option_env) does.
/// - Produces a compile-time error when the environment variable cannot be parsed into an IPv6
///   address.
#[macro_export]
macro_rules! ipv6_addr_from_env {
    // $doc is currently unused
    ($env_var:literal, $doc:literal $(,)?) => {
        const {
            if let Some(str_value) = option_env!($env_var) {
                $crate::const_str::ip_addr!(v6, str_value)
            } else {
                $crate::env::const_panic::concat_panic!(
                    "`",
                    $env_var,
                    "` environment variable was expected to provide the ",
                    $doc,
                );
            }
        }
    };
}

/// Reads an IPv6 address at compile time from the given environment variable, produces an
/// [`Ipv6Addr`](core::net::Ipv6Addr).
///
/// - The `$default` parameter allows to provide a fallback value for when the environment variable
///   is not found.
/// - The `$doc` parameter allows to provide a documentation string for this tunable (see
///   [`str_from_env!`](str_from_env)).
///
/// # Errors
///
/// - Produces a compile-time error when [`option_env!`](option_env) does.
/// - Produces a compile-time error when the environment variable cannot be parsed into an IPv6
///   address.
#[macro_export]
macro_rules! ipv6_addr_from_env_or {
    // $doc is currently unused
    ($env_var:literal, $default:literal, $doc:literal $(,)?) => {{
        const {
            let str_addr = if let Some(str_value) = option_env!($env_var) {
                str_value
            } else {
                $default
            };
            $crate::const_str::ip_addr!(v6, str_addr)
        }
    }};
}

/// Reads an eui48 at compile time from the given environment variable, produces an
/// `[u8; 6]`, matched to the endianness of the target.
///
/// - The `$doc` parameter allows to provide a documentation string for this tunable (see
///   [`str_from_env!`](str_from_env)).
///
/// # Errors
///
/// - Produces a compile-time error when [`option_env!`](option_env) does.
/// - Produces a compile-time error when the environment variable cannot be parsed into a eui48
#[macro_export]
macro_rules! eui48_from_env {
    // $doc is currently unused
    ($env_var:literal, $doc:literal $(,)?) => {{
        const {
            const str_addr: &str = if let Some(str_value) = option_env!($env_var) {
                str_value
            } else {
                $crate::env::const_panic::concat_panic!(
                    "`",
                    $env_var,
                    "` environment variable was expected to provide the ",
                    $doc,
                );
            };
            let mut eui48: [u8; 6] =
                $crate::const_str::hex!($crate::const_str::replace!(str_addr, ":", ""));
            // Human readable eui48 is big endian.
            eui48.reverse();
            eui48
        }
    }};
}
