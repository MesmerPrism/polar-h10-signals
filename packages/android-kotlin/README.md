# Android / Quest Kotlin Source Package

This folder is intentionally not a full Android app. Copy the Kotlin files into
an Android phone app, Quest APK, or Unity Android plugin that already owns:

- runtime Bluetooth permissions
- scanning and device selection
- GATT operation queuing
- lifecycle/reconnect policy
- storage, broker, LSL, OSC, or Unity event routing

`PolarH10Protocol.kt` is platform-neutral Kotlin protocol code.
`PolarH10AndroidBridge.kt` is a thin Android BLE helper: it locates the H10
characteristics, builds descriptor writes and PMD commands, and decodes
notifications when your app's `BluetoothGattCallback` receives them.

The bridge does not hide Android's asynchronous GATT queue. Host apps should
serialize descriptor writes, characteristic writes, and MTU requests according
to their existing BLE stack.
