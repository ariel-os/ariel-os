# Adding Support for Microcontrollers

> [!IMPORTANT]
> Unless documented in the User Guide, please expect the module and context names that are defined in the `laze-project.yml` file to change.
> We're still figuring out a proper naming scheme.

## Adding Support for an MCU from a Supported MCU family

- In `laze-project.yml`:
  - Add a laze context for the MCU (if it does not already exist).
    - `parent`: The closest Embassy HAL's laze context.
    - `selects`: A [rustc-target](#adding-support-for-a-processor-architecture) module or one of the `cortex-m*` modules if applicable.
    - `provides`: laze modules, mostly named `has_*`, that list the functionality supported by the MCU and for which support is implemented.
    - `env`: Various laze variables listed in [the table below](#laze-variables-for-mcu-laze-contexts).
- In `doc/support_matrix.yml`:
  - Add an entry under `chips`, with the laze context and supported features.
  - Update the generated support pages from the book using `laze build update-book`.
- In `boards/ariel-chips.yaml`:
  - Add the new laze context name to the list of `chips`.

MCU-specific items inside Ariel OS crates are gated behind
`#[cfg(context = $CONTEXT)]` attributes, where `$CONTEXT` is the [MCU's `laze
context` name](./build-system.md#laze-contexts).
These need to be expanded for adding support for the new MCU.

At least the following crates may need to be updated:

- The Ariel OS HAL crate for the MCU family.
- `ariel-os-storage`
- `ariel-os-embassy`

### laze Variables for MCU laze Contexts

| laze Variable                   | Used by/for                                    | Description                                                                                                                                  |
| ------------------------------- | ---------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| `PROBE_RS_CHIP`                 | [probe-rs][probe-rs-book]                      | The [probe-rs target][probe-rs-target-website] for the MCU (from the "Variant" column).                                                      |
| `RUSTFLAGS`                     | Passing `--cfg` flags                          | In particular, allows selecting MCU-dependent implementations of specific functionality.                                                     |
| `CHIP_NVM_START_ADDRESS`        | Generating linker scripts and partition tables | The start address of the [non-volatile memory][nvm-glossary-book] in the address space. It may already be defined by a laze context for the MCU family, and only needs to be overwritten if different for the MCU or compilation target within the MCU. |
| `CHIP_NVM_SIZE_BYTES`           | Generating linker scripts and partition tables | The total size of the in-package non-volatile memory, in bytes.                                                                              |
| `CHIP_NVM_PAGE_SIZE_BYTES`      | Generating linker scripts and partition tables | The size of a flash page, in bytes. Only required when the non-volatile memory is flash memory, and currently only when the size is the same for all pages. It may already be defined by a laze context for the MCU family, and only needs to be overwritten if different for the MCU. |
| `CHIP_RAM_START_ADDRESS`        | Generating linker scripts                      | The start address of the RAM in the address space. It may already be defined by a laze context for the MCU family, and only needs to be overwritten if different for the MCU or compilation target within the MCU. |
| `CHIP_RAM_SIZE_BYTES`           | Generating linker scripts                      | The total size of the in-package RAM, in bytes. |
| `BOOTLOADER_SECTION_SIZE_PAGES` | Generating linker scripts                      | The minimum number of flash pages required to accommodate the bootloader binary in its default configuration. Only needed on non-ESP32 MCUs. |

> [!NOTE]
> Other variables exist but are not currently documented as they are much less frequently needed.

### Extra Steps for Some MCU Families

#### `stm32`

- Each STM32 MCU needs an entry for configuring the clock config, in `src/ariel-os-stm32/src/rcc.rs`'s `default()`.
- USB and HWRNG support requires passing the appropriate `--cfg` `capability`, through the [`RUSTFLAGS` laze variable](#laze-variables-for-mcu-laze-contexts), depending on which implementation is used by the STM32 MCU.

#### `esp32`

- Some ancillary esp-hal crates require a chip-specific feature to be enabled. You will need to add a device-specific dependency section to `ariel-os-debug`, and `ariel-os-esp`, similar to the existing ones.

## Adding Support for an Embassy HAL/MCU family

As of this writing, Ariel OS supports most HALs that Embassy supports,
including `esp-hal`, `nrf`, `rp`, and `stm32`, but excluding `std` and `wasm`.

The steps to add support for another Embassy supported HAL are:

- `src/ariel-os-hal`:
  - `Cargo.toml`: Add a dependency on the Embassy HAL crate.
  - `src/lib.rs`: Add the Ariel OS HAL to the dispatch logic.
- Create a new Ariel OS HAL crate (similar to `ariel-os-nrf`).

## Adding Support for a Processor Architecture

Each rustc target needs its own module in `laze-project.yml`.
If the processor architecture that is being added is not listed yet, you will
need to take care of that.

Example:

```yaml
modules:
  # ...
  - name: thumbv6m-none-eabi
    env:
      global:
        RUSTC_TARGET: thumbv6m-none-eabi
        CARGO_TARGET_PREFIX: CARGO_TARGET_THUMBV6M_NONE_EABI
        RUSTFLAGS:
          - --cfg armv6m
```

The variables `RUSTC_TARGET` and `CARGO_TARGET_PREFIX` need to be adjusted.
Add `--cfg $HAL` as needed.

Chances are that if you need to add this, you will also have to add support for
the processor architecture to `ariel-os-bench`, `ariel-os-rt`, `ariel-os-threads`.

[probe-rs-book]: ./flashing-debugging.md#debug-interfaces-protocols-and-probes
[probe-rs-target-website]: https://probe.rs/targets/
[nvm-glossary-book]: ./glossary.md#non-volatile-memory
