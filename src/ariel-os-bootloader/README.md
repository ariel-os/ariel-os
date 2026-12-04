# ariel-os-bootloader

Ariel OS bootloader, based on [embassy-boot](https://docs.rs/embassy-boot/0.7.0/embassy_boot/). This bootloader allows updating applications on MCU families that do not provide their own second-stage bootloader. It supports swapping the application partition with a DFU partition in non-volatile memory, in a way that is robust to power failures. The DFU partition must have been populated by the application or another mechanism before triggering the bootloader's swapping of the partitions and rebooting.

## Flashing

```
laze -C src/ariel-os-bootloader/ build -b nrf52840dk run
```
