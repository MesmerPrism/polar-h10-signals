# Polar H10 Signals Agent Guide

This repository is public, source-first integration code for Polar H10 signal
paths. Keep it minimal, portable, and independent of private app runtimes.

## Public Boundary

Do not commit:

- raw sensor captures, private study identifiers, local device addresses, or
  headset serials
- app package names, signing config, generated APK/MSIX artifacts, or local
  run bundles
- private stream names, research-task logic, or downstream app behavior

Use generic terms such as "host app", "target app", "Android BLE owner",
"Windows BLE owner", and "broker consumer".

## Source Style

Protocol constants and PMD command bytes must be source-anchored. When adding
or changing protocol code, update `docs/protocol-sources.md` and keep code
comments close to the relevant command, frame, or UUID family.

Primary public anchors:

- Polar BLE SDK: <https://github.com/polarofficial/polar-ble-sdk>
- Mesmer Prism PolarH10 protocol docs:
  <https://mesmerprism.github.io/PolarH10/reference/protocol/overview.html>
- Bluetooth SIG Heart Rate Service and Heart Rate Measurement references

Do not reproduce proprietary Polar documentation. Describe behavior in our own
words and point to public sources.

## Validation

Run the relevant checks before pushing:

```powershell
cargo fmt --all --check
cargo test --workspace
dotnet build .\packages\dotnet\PolarH10.Signals\PolarH10.Signals.csproj
```

The Android and Unity folders are source packages, not full apps. Validate them
by keeping dependencies obvious and documenting the host-app responsibilities.
