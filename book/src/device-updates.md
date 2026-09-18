# Device Updates

Ariel OS provides facilities to update deployed devices.
Full-firmware updates rely on the combination of two mechanisms: a multi-partition bootloader with rollback support, which expects an update payload to be written in one of the partition, and separate mechanisms to fetch and populate that partition with the update payload, over different transports.

> [!NOTE]
> Ariel OS may later support updating only part of the deployed application, or its runtime configuration, in specific cases.
