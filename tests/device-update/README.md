# device-update

This shows how to use the device update feature of Ariel OS.

## Generating update binaries

This is a two-step process.

First, build the app you want to update to with the `device-update` module enabled, for example:

```
laze -C tests/device-update/ build  -b seeedstudio-xiao-esp32c6 -s log -s device-update run
```

Then strip the built binary of its metadata:

- For esp, use `espflash save-image --chip <chip_name> <source> <destination>`, for example:
  ```sh
  espflash save-image --chip esp32c6 build/bin/seeedstudio-xiao-esp32c6/cargo/riscv32imac-unknown-none-elf/release/hello-world tests/device-update/bins/esp32c6-hello-world.bin
  ```
- For other targets, use `llvm-objcopy -O binary <source> <destination>`, for example:
  ```sh
  llvm-objcopy -O binary build/bin/nrf52840dk/cargo/thumbv7em-none-eabihf/release/hello-world tests/device-update/bins/nrf52840-hello-world.bin
  ```
