# Multi-Partition Bootloaders

Full-firmware updates require a bootloader that supports two partitions, to allow recovering from an incomplete update process or rolling back a buggy firmware update.
Some microcontrollers provide their own multi-partition bootloader.
Currently, Ariel OS uses the vendor-provided multi-partition bootloader on ESP32 microcontrollers only.
On other microcontrollers, Ariel OS provides its own multi-partition bootloader, called `ariel-os-bootloader`.

<!-- NOTE: The RP2350 bootrom supports multiple partitions. -->
> [!NOTE]
> Some microcontrollers rely on a [ROM][rom-glossary-book] bootloader at boot.
> Some of these microcontrollers may additionally use a second-stage bootloader in typical use cases, that is stored in [non-volatile memory][non-volatile-memory-glossary-book] and flashed in combination with the application: this second-stage bootloader may only be tasked with initializing the microcontroller, or may also provide more advanced functionality, including multi-partition support.
> In some rare cases, ROM bootloaders may themselves support multiple partitions.

## Requirements on the Multi-Partition Bootloader

To be usable for full-firmware updates, the multi-partition bootloader used must support at least two partitions, to store the firmware and the update payload.
It should also allow switching between partitions in a way that is robust to power failures, and support automatic rollback if the newly run update appears to be buggy.

Two partition schemes generally exist and can be used for full-firmware updates:

- A pair of an Active partition and a DFU partition, where the bootloader always boots into the *Active* partition, and
- A/B partitions, where the bootloader boots into either of them depending on the boot configuration.

<!-- NOTE: ESP32s with ESP-IDF 2nd stage bootloader support A/B partitions. -->
<!-- NOTE: RP2350's bootloader supports A/B partitions with address translation. -->
The A/B partition scheme however requires a hardware mechanism to translate addresses, unless position-independent code is used, since the firmware is executed from a varying location in non-volatile memory, which makes it possible to use only on microcontrollers that support it.

> [!NOTE]
> In the following, we call "inactive" the partition where the current firmware is not executing from, where the application is to write the update payload.

## Carrying Out an Update

To update its firmware, the application is responsible for carrying out the follow steps:

<!-- NOTE: The application marks the update as ready using <https://docs.rs/embassy-boot/0.7.0/embassy_boot/struct.FirmwareUpdater.html#method.mark_updated>. -->
1. Obtaining the update payload and populating the inactive partition in non-volatile memory with it.
1. Checking the integrity of the written update payload: if the integrity check fails, it is imperative for the application to erase the written update payload so it cannot be used for attacks (as a way of populating the NVM with code or data).
1. Marking the update as ready (with a flag in non-volatile memory) for the bootloader.
1. Triggering a microcontroller reset to enter the bootloader.
1. Marking the update as successful, after the application boots again, and after checking it operates properly.

## Requirements of Ariel OS's Bootloader

Ariel OS's bootloader implements the Active+DFU partition scheme and expects the following partitions in [non-volatile memory][non-volatile-memory-glossary-book]:


<figure>
<pre>
.------------.
|            |
| Bootloader |
|            |
+------------+ -
|            |
| Bootloader | ^
|   state    | | 1 page
|            | v
|            |
+------------+ -
|            |
'            '
|   Active   |
'  partition '
|            |
|            |
+------------+ -
|            |
|            |
'            ' ^
|    DFU     | | One more page than Active
'  partition ' v
|            |
|            |
'------------' -
</pre>
    <figcaption class="text-center">Non-volatile memory layout when using Ariel OS's bootloader</figcaption>
</figure>

> [!NOTE]
> The name of the DFU partition is unrelated to the USB DFU protocol; other mechanisms may be used to populate it.

## Ariel OS's Bootloader's Behavior

<!-- NOTE: reference: <https://blog.drogue.io/firmware-updates-part-1/#power-fail-safety>. -->
Ariel OS's bootloader is always executed first by the microcontroller reset.
When an update has not been marked as ready by the application (which is the normal booting process), the bootloader then jumps to the application.
When an update *has* been marked as ready, the bootloader swaps the contents of the Active partition and of the DFU partition in a way that is robust to power failure.
When swapping is complete, the bootloader clears the "update ready" flag, and then jumps to the application as usual.
If the update should be rolled backed (see below), the bootloader swaps back the Active and DFU partitions.

TODO: consider providing some guarantees about what the bootloader does not modify.

This process is robust to power failures:

- If swapping is interrupted, the bootloader detects this as the "update ready" flag is still set, and simply resums the swapping.
- Similarly, rollback resumes if interrupted.

If the bootloader runs while swapping has previously completed but the update has not been marked as successful by the application, it concludes that that the new firmware is not operating properly and initiates a rollback, swapping back the partitions.
On supported microcontrollers, the bootloader sets up a watchdog to automatically trigger reset after a fixed duration, to allow rebooting into the bootloader if the application is not responsive after an update.

TODO: document no rollback loop

> [!IMPORTANT]
> Currently the behavior is not compatible with [persistent storage][storage-book]: attempting to use it will result in the storage contents functionally being deleted on each device update.

> [!TIP]
> `ariel-os-bootloader` currently uses [`embassy-boot`][embassy-boot-embassy-book] for its bootloader implementation.

> [!NOTE]
> Currently the bootloader itself does check the update payload for integrity or authenticity.
> The application is responsible for doing this, after populating the DFU partition.

## Using Ariel OS's Bootloader

Ariel OS's bootloader is a regular Ariel OS application and is called `ariel-os-bootloader`.
This section explains how to build and flash the bootloader and an application from an out-of-tree application.

Before flashing the bootloader and the application, the non-volatile memory should first be [entirely erased][flashing-book]:

```sh
laze -C build/imports/ariel-os/src/ariel-os-bootloader build -b <builder> flash-erase-all
```

TODO: change the laze module name.

Then, to use an Ariel OS application in combination with Ariel OS's bootloader, the application must be compiled with the `device-update` [laze module][laze-modules-book].
It can then be built and [flashed][flashing-book] normally, using the `flash` task.

From an [out-of-tree application][ariel-os-oot-application-book], the bootloader can then be compiled, flashed, and run using the following:

```sh
laze -C build/imports/ariel-os/src/ariel-os-bootloader build -b <builder> run
```

> [!NOTE]
> [Logging][logging-book] is disabled by default in the bootloader.

> [!IMPORTANT]
> It is recommended to flash the bootloader last, so that the bootloader does not attempt to run a non-existent application in case of unwanted reset.

TODO: the application must mark the boot as successful, or else the bootloader will rollback.

TODO: document the watchdog behavior

## Using Manufacturers' Bootloaders

### ESP-IDF Bootloader

<!-- NOTE: Bootloaders shipped by `espflash`: <https://github.com/esp-rs/espflash/tree/aab8caba498db0886a690d795f0f3ff661b0a192/espflash/resources/bootloaders>. -->
<!-- NOTE: Handling by probe-rs: <https://github.com/probe-rs/probe-rs/blob/b1e62f2013ff67aae7fea1fa1015994aa838c036/probe-rs-espressif/src/image_format.rs#L51-L53>. -->
On all ESP32 MCUs, Ariel OS currently relies on the [ESP-IDF bootloader][esp-idf-bootloader-docs], which is distributed and automatically flashed by [`espflash`][flashing-through-bootloaders-book] and [probe-rs][flashing-debug-interface-book].
The ESP-IDF bootloader uses [A/B partitions](#requirements-on-the-multi-partition-bootloader), as ESP32 MCUs feature hardware support for address translation.
It requires a partition table, that is automatically generated by Ariel OS and passed to the flashing host tool.
That second-stage bootloader is flashed at the same time as the application, and does not need to be flashed separately.

<!-- NOTE:
- The ESP32-C2, ESP32-C3, ESP32-C6, ESP32-C61, ESP32-H2, ESP32-H21, ESP32-S3 expect the second-stage bootloader to be at 0x0.
- The plain ESP32 and the ESP32-S2 expect the second-stage bootloader to be at 0x1000.
- The ESP32-C5, ESP32-H4, ESP32-S31, ESP32-P4 expect the second-stage bootloader to be at 0x2000.

See: <https://docs.espressif.com/projects/esp-idf/en/v6.1/esp32c3/api-guides/startup.html>.
-->

<figure>
<pre>
.------------. - 0x0000
|     ...    |
+------------+ - 0x0000/0x1000/0x2000 (depends on MCU)
|            |
|   "ESP-IDF"|
| bootloader |
|            |
+------------+
|     ...    |
+------------+ - 0x8000
|            |
|   "ESP-IDF"| ^
|  partition | | 1 page
|    table   | v
|            |
+------------+ - 0x9000
|            |
|            | ^
|   otadata  | | 2 pages
|            | v
|            |
+------------+ - 0xb000
|     ...    |
+------------+ - "64-KiB aligned"
|            |
|            |
'            '
|    ota_0   |
'            '
|            |
|            |
+------------+ - "64-KiB aligned"
|            |
|            |
'            ' ^
|    ota_1   | | Same size as ota_0
'            ' v
|            |
|            |
+------------+ -
|     ...    |
'------------'
</pre>
    <figcaption class="text-center">Non-volatile memory layout when using the ESP-IDF bootloader with Ariel OS</figcaption>
</figure>

<!-- NOTE: In the future, RP2350 bootrom's A/B partitions could be supported. -->

## Populating the Inactive Partition With the Update Payload

As mentioned above, the application is generally responsible for populating the inactive partition with the update payload, to be picked up by the bootloader.
The application can implement fetching the update payload from the network, or through other means.
Alternatively, the inactive partition may be populated by circumventing the application, for instance through the [debug interface][debug-interface-book] or over ROM bootloaders' protocols (e.g., [DfuSe][flashing-through-bootloaders-dfuse-book] on STM32 MCUs or PICOBOOT on RP MCUs), before marking the update as ready.

The inactive partition can be populated while the device is normally operating (e.g., an update payload may be fetched by the application in the background).

TODO: should *erase* from NVM if integrity check fails: would otherwise allow an attacket to have arbitrary code/data on the device
Must check integrity after populating, before marking as ready for bootloader

[ariel-os-oot-application-book]: ./getting-started.md#starting-an-application-project-from-a-template-repository
[embassy-boot-embassy-book]: https://embassy.dev/book/#_bootloader
[rom-glossary-book]: ./glossary.md#rom
[non-volatile-memory-glossary-book]: ./glossary.md#non-volatile-memory
[storage-book]: ./storage.md
[debug-interface-book]: ./flashing-debugging.md#debug-interfaces-protocols-and-probes
[flashing-through-bootloaders-dfuse-book]: ./flashing-debugging.md#:~:text=DfuSe
[flashing-book]: ./flashing-debugging.md#flashing-a-board
[flashing-debug-interface-book]: ./flashing-debugging.md#flashing-trough-debug-interface-protocols
[flashing-through-bootloaders-book]: ./flashing-debugging.md#flashing-through-bootloaders
[laze-modules-book]: ./build-system.md#laze-modules
[logging-book]: ./logging.md
[esp-idf-bootloader-docs]: https://docs.espressif.com/projects/esp-idf/en/v6.1/esp32/api-guides/bootloader.html
