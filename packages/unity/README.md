# Unity Integration Notes

Unity Quest projects should treat this folder as the C# side of an integration,
not as a complete BLE implementation.

Recommended paths:

1. Use the Android Kotlin package as a Unity Android plugin. The plugin owns
   Android BLE and forwards decoded events into Unity.
2. Use a Quest broker or companion process to publish `bio:polar_hr_rr`,
   `bio:polar_ecg`, and `bio:polar_acc`, then consume those events in Unity.
3. Use the .NET protocol package in editor tools or desktop test harnesses that
   replay captured payloads.

`PolarH10SignalEvent.cs` is a plain serializable DTO that mirrors the public
event schema and avoids app-specific scene or simulation behavior.
