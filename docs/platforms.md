# Platform Notes

The packages are small on purpose. They make signal payloads easy to decode and
commands easy to write, but each host platform still owns device permissions
and lifecycle.

## Windows

Use the .NET package from `packages/dotnet/PolarH10.Signals` inside a WinRT BLE
capture service or desktop app.

Host responsibilities:

- scan or connect to the H10
- request/observe a useful MTU when available
- enable Heart Rate Measurement notifications
- enable PMD Control Point indications
- enable PMD Data notifications
- pass notification payloads into `PolarH10Protocol`
- write command bytes returned by `BuildGetSettingsRequest`,
  `BuildStartEcgRequest`, `BuildStartAccRequest`, and `BuildStopRequest`

## Android Phone

Use the Kotlin source package under `packages/android-kotlin`. It avoids taking
over your app's BLE stack. Android apps still need to declare and request the
right Bluetooth permissions for their target SDK and serialize GATT operations.

For Android 12 and later this usually includes `BLUETOOTH_SCAN` and
`BLUETOOTH_CONNECT`. Older target/device combinations may also require location
permission for BLE scans.

## Quest / Android APK

Quest apps can use the same Android Kotlin source package because the headset
BLE path is still Android framework BLE. Keep the PMD owner explicit: if the
Quest broker owns PMD, desktop and Unity tools should consume broker events
instead of opening a second raw PMD connection to the same strap.

## Unity Quest

Unity does not expose Android BLE directly as a portable C# API. Use one of
these paths:

- include the Kotlin source package in an Android plugin and forward decoded
  events into Unity
- let a Quest broker own the Polar H10 and consume `bio:polar_hr_rr`,
  `bio:polar_ecg`, and `bio:polar_acc` events
- use the .NET protocol package only for editor-side tests, captured payloads,
  or desktop tooling

`packages/unity` contains a small event DTO for Unity scripts that consume
events after Android or broker-side acquisition has already happened.
