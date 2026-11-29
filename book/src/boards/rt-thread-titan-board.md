# RT-Thread Titan Board

## References

- [Manufacturer link](https://web.archive.org/web/20261129023930/https://github.com/RT-Thread-Studio/sdk-bsp-ra8p1-titan-board)

## laze Builders

For more information on laze builders, check out [this page](../build-system.md#laze-builders).

### `rt-thread-titan-board`

- **Tier:** 3
- **Chip:** [RA8P1](../chips/ra8p1.md)
- **Chip Ariel OS Name:** `ra8p1`

To target this laze builder, run the following command in the root of your Ariel OS app:

```bash
laze build -b rt-thread-titan-board
```

#### Support Matrix

|Functionality|Support Status|
|---|:---:|
|Debug Channel|<span title="supported">✅</span>|
|Logging|<span title="supported">✅</span>|
|GPIO|<span title="supported">✅</span>|
|I2C Controller Mode|<span title="available in hardware, but not currently supported by Ariel OS">❌</span>|
|SPI Main Mode|<span title="available in hardware, but not currently supported by Ariel OS">❌</span>|
|UART|<span title="available in hardware, but not currently supported by Ariel OS">❌</span>|
|Ethernet|<span title="available in hardware, but not currently supported by Ariel OS">❌</span>|
|User USB|<span title="available in hardware, but not currently supported by Ariel OS">❌</span>|
|Ethernet over USB|<span title="available in hardware, but not currently supported by Ariel OS">❌</span>|
|Wi-Fi|<span title="not available on this piece of hardware">–</span>|
|Bluetooth Low Energy|<span title="not available on this piece of hardware">–</span>|
|Hardware Random Number Generator|<span title="supported">✅</span>|
|Persistent Storage|<span title="available in hardware, but not currently supported by Ariel OS">❌</span>|

#### Additional Notes

Based on `ra-metapac` in Secure mode, linking into the 1 MiB internal MRAM at `0x02000000` and 1488 KiB SRAM at `0x22000000`.
Hardware RNG seeding mixes `INFO.uidr` with clock-jitter entropy across `MOCO` (`GPT32_0`) and `LOCO` (`AGT0`) rather than the RSIP-E50D peripheral.

<p>Legend:</p>

<dl>
  <div>
    <dt>✅</dt><dd>supported</dd>
  </div>
  <div>
    <dt>☑️</dt><dd>supported with some caveats</dd>
  </div>
  <div>
    <dt>🚦</dt><dd>needs testing</dd>
  </div>
  <div>
    <dt>❌</dt><dd>available in hardware, but not currently supported by Ariel OS</dd>
  </div>
  <div>
    <dt>–</dt><dd>not available on this piece of hardware</dd>
  </div>
</dl>
<style>
dt, dd {
  display: inline;
}
</style>


  