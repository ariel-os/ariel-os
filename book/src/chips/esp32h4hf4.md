# ESP32-H4HF4

## Chip Info

- **Ariel OS Name:** `esp32h4hf4`

## Support Matrix

|Functionality|Support Status|
|---|:---:|
|Debug Channel|<span title="supported">✅</span>|
|Logging|<span title="supported">✅</span>|
|GPIO|<span title="needs testing">🚦</span>|
|I2C Controller Mode|<span title="needs testing">🚦</span>|
|SPI Main Mode|<span title="needs testing">🚦</span>|
|UART|<span title="needs testing">🚦</span>|
|Ethernet|<span title="not available on this piece of hardware">–</span>|
|User USB|<span title="available in hardware, but not currently supported by Ariel OS">❌</span>[^the-usb-driver-currently-only-supports-the-full-speed-usb-otg-peripheral-of-the-esp32-s2-and-esp32-s3]|
|Ethernet over USB|<span title="available in hardware, but not currently supported by Ariel OS">❌</span>[^requires-user-usb-support]|
|Wi-Fi|<span title="not available on this piece of hardware">–</span>|
|Bluetooth Low Energy|<span title="supported">✅</span>|
|Hardware Random Number Generator|<span title="supported">✅</span>|
|Persistent Storage|<span title="available in hardware, but not currently supported by Ariel OS">❌</span>[^requires-partitioning-support]|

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




[^the-usb-driver-currently-only-supports-the-full-speed-usb-otg-peripheral-of-the-esp32-s2-and-esp32-s3]: The USB driver currently only supports the full-speed USB OTG peripheral of the ESP32-S2 and ESP32-S3.
[^requires-user-usb-support]: Requires user USB support.
[^requires-partitioning-support]: Requires partitioning support.