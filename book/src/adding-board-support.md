# Adding Support for a Board

This document serves as a guide as to what is currently needed for adding support
for a board/device to Ariel OS.

Feel free to report anything that is unclear or missing!

> [!NOTE]
> This guide requires working on your own copy of Ariel OS.
> You may want to fork the repository to easily upstream your changes later.

## Picking the Board's Name

In documentation and other texts, the board should be referred to using the manufacturer name encoded as closely as allowed by Unicode.

For file names (especially [SBD files](#creating-an-sbd-file)) and laze builders, the conventions to follow for the board name are based on [RIOT OS's RDM0003][riot-os-rdm0003].
In particular:

- When the manufacturer is clearly identified, the board name must be prefixed with the manufacturer name, unless the board name itself already comprises a prefix that is unique to the manufacturer.
- The board name should generally follow the manufacturer's name for the board: spaces (or groups of other characters that are neither numbers or letters) are replaced with dashes.
- Variant and version markers relevant to software should be included: in particular, differences in memory sizes should appear in the board name.
  Each variant and version therefore results in a different board name and [SBD file](#creating-an-sbd-file).
- The board name's letters must be lowercase.

## Checklist

- Ensure that the chip [is supported][chip-support-list]; if the chip is not supported, see the page about [adding support for an MCU][adding-mcu-support-book] to add support for it.
- [Create a new SBD file](#creating-an-sbd-file) `boards/<your-board-name>.yaml`.
- In `doc/support_matrix.yml`:
  - Add an entry under `builders`.
  - Add an entry under `boards`, that references that new builder.
    Include a link to a `web.archive.org` snapshot that describes the board.
  - Update the generated support pages from the book using `laze build update-book`.

> [!TIP]
> To build every example and test for a board the following command can be used (as this is only for compilation the credentials do not need to be valid):
>
> ```sh
> CONFIG_WIFI_NETWORK='test' CONFIG_WIFI_PASSWORD='password' laze build --global -b <builder>
> ```

## Creating an SBD file

### Boards and SBD Files

Ariel OS uses [SBD files][sbd-book] to describe boards.
Each file corresponds to a physical board.
Boards having multiple MCUs, or MCUs with multiple compilation targets, still require only a single file, but multiple `targets` entries are used to describe the different compilation targets.
When adding support for a new board, it is usually best to copy and adapt an existing one instead of starting from scratch.

### Schema and Guidelines for SBD Items

The SBD schema is defined and documented by the [`sbd-gen-schema` package][sbd-gen-schema-docsrs].
The following sections provide guidelines for each item class, to follow when writing an SBD file to be added in tree.

#### SBD Item Classes

##### `chip`

The board's chip, needs to correspond to an existing laze context listed in `boards/ariel-chips.yaml`.

##### `leds`

The LEDs present on the board, that can be controlled by the MCU.
Currently, each color channel of a multicolor LED is modeled as an individual LED.
Addressable LEDs are not part of this item class.

##### `buttons`

Push-buttons present on the board.
Push-buttons are typically monostable tactile switches.

##### `switches`

Switches present on the board.
Push-buttons qualify as switches, but it is generally preferable to add them as `buttons`.

##### `i2c`

I2C buses present on the board.
To qualify, there should be at least either:

- I2C nodes on the board,
- A pair of pull-up resistors strong enough for I2C operation on the board (even if the lines are only exposed on connectors without other nodes on the board),
- A connector whose pins are dedicated to I2C (e.g., Grove, STEMMA QT, Qwiic, Arduino Modulino, mikroBUS),
- A well-known connector/header/pinout that conventionally includes I2C pins (e.g., Arduino headers, Seeed Studio XIAO pinout).

Some aliases should use the following conventions:

- `ArduinoI2c`: The I2C bus is exposed on Arduino headers.
- `QwiicI2c`: The I2C bus is exposed on a Qwiic connector.

##### `uarts`

UART RX/TX present on the board.
Currently only host-facing UARTs should be added.
Host-facing UARTs are UARTs exposed through a USB ⟷ UART adapter present on the board (or an interface MCU or equivalent acting as such adapter).

### Extra Steps for Some MCU Families

#### `stm32`

- STM32 chips do not have a dedicated SWI, so you need to choose one. Select any unused interrupt, typically that of the WWDG, and set the `targets.<board_name>.ariel.swi` field in the SBD file.

### Regenerating the Board Package

With the SBD file in place, regenerate the `ariel-os-boards` crate.
To do that, install [`sbd-gen`][sbd] with `cargo install sbd-gen`, then run the following command from the `ariel os` repository root:

```sh
sbd-gen generate-ariel boards -o src/ariel-os-boards --mode update
```

[sbd]: https://github.com/ariel-os/sbd
[sbd-gen-schema-docsrs]: https://docs.rs/sbd-gen-schema/latest/sbd_gen_schema/
[sbd-book]: ./structured-board-descriptions.md
[ci-builder-lists]: https://github.com/ariel-os/ariel-os/blob/5c23c04cd51c5cfebd561c9d27a47d4e26cdb649/.github/workflows/build.yml#L147-L168
[i2c-pull-up-resistors-book]: ./i2c.md#configuring-other-settings
[chip-support-list]: ./chips/index.md
[adding-mcu-support-book]: ./adding-mcu-support.md
[riot-os-rdm0003]: https://github.com/RIOT-OS/RIOT/blob/066ffa11188cdc9ced3095d4f5c8b8dfe481d926/doc/memos/rdm0003.md
