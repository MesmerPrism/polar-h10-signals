# Protocol Sources

This repository keeps protocol bytes close to their public source trail. The
goal is to make integration code useful without asking readers to trust magic
constants.

## Primary Anchors

1. Polar BLE SDK

   Repository: <https://github.com/polarofficial/polar-ble-sdk>

   The SDK is MIT licensed. Its source and technical documentation are the
   public reference used here for Polar PMD service identifiers, measurement
   type identifiers, command structure, and frame families.

2. Mesmer Prism PolarH10 protocol reference

   Site: <https://mesmerprism.github.io/PolarH10/>

   Protocol overview:
   <https://mesmerprism.github.io/PolarH10/reference/protocol/overview.html>

   The earlier Windows project documents the GATT map, PMD commands, ECG frame
   format, ACC frame format, and Heart Rate Measurement decoding used by the
   current source packages.

3. Bluetooth SIG Heart Rate Service

   Heart Rate Service UUID `0x180D`, Heart Rate Measurement characteristic
   `0x2A37`, and CCCD descriptor `0x2902` are standard Bluetooth GATT items.
   RR intervals in Heart Rate Measurement payloads are encoded in units of
   `1/1024 s`.

## Mapping Used By This Repo

| Area | Source trail | Code locations |
| --- | --- | --- |
| Heart Rate Service UUIDs | Bluetooth SIG Heart Rate Service; PolarH10 `gatt-map` page | Rust `HEART_RATE_SERVICE_UUID`; .NET `PolarH10Gatt`; Kotlin `PolarH10Gatt` |
| Heart Rate Measurement payload | Bluetooth SIG Heart Rate Measurement; PolarH10 `hr-measurement` page | `decode_heart_rate_measurement`; `DecodeHeartRateMeasurement`; `decodeHeartRateMeasurement` |
| PMD service and characteristics | Polar BLE SDK; PolarH10 `gatt-map` page | PMD service/control/data constants in every package |
| PMD get/start/stop commands | Polar BLE SDK; PolarH10 `pmd-commands` page; PolarH10 Windows `PolarPmdCommandBuilder` tests | PMD command builders in Rust, .NET, and Kotlin |
| ECG PMD frame | Polar BLE SDK; PolarH10 `ecg-format` page; PolarH10 `PolarEcgDecoder` tests | ECG decoders in Rust, .NET, and Kotlin |
| ACC PMD frame | Polar BLE SDK; PolarH10 `acc-format` page; PolarH10 `PolarAccDecoder` tests | ACC decoders in Rust, .NET, and Kotlin |

## PMD Command Defaults

The packages expose command builders with these defaults:

| Stream | Sample rate | Resolution | Range | Command notes |
| --- | ---: | ---: | ---: | --- |
| ECG | 130 Hz | 14 bit | none | `0x02 0x00` followed by sample-rate and resolution TLVs |
| ACC | 200 Hz | 16 bit | 8 g | `0x02 0x02` followed by range, sample-rate, and resolution TLVs |

The ACC TLV order is range, sample rate, resolution. That order follows the
earlier PolarH10 Windows command builder and the current Android/Quest PMD
smoke paths. Host apps should still query settings first and adapt if a device
or firmware reports a different supported set.

## Frame Support Boundary

The first package release decodes:

- standard HR/RR notifications
- uncompressed ECG PMD frame type `0x00`
- uncompressed ACC PMD frame type `0x01`

Compressed ACC delta frames are intentionally not decoded yet. The Kotlin
Android smoke code in older app work contains experimental compressed handling,
but this public package keeps compressed ACC out until the compressed format is
covered by source-linked fixtures and tests.

## License And Attribution

This repository is independent and MIT licensed. It does not reproduce
proprietary Polar documentation. Protocol descriptions are written in our own
words and point back to public source material.
