# Event Schema

These event names are deliberately transport-neutral. Use them for local app
callbacks, broker events, JSONL records, OSC routes, LSL stream naming, or
Unity message routing.

## `bio:polar_hr_rr`

Decoded from standard BLE Heart Rate Measurement notifications.

```json
{
  "stream": "bio:polar_hr_rr",
  "bpm": 62,
  "rr_intervals_ms": [968.75, 984.375],
  "energy_expended": null,
  "receive_unix_ns": 1779630000000000000
}
```

## `bio:polar_ecg`

Decoded from PMD Data notifications where measurement type is ECG.

```json
{
  "stream": "bio:polar_ecg",
  "sensor_timestamp_ns": 123456789,
  "samples_microvolts": [12, 18, 9, -4],
  "receive_unix_ns": 1779630000000000000
}
```

## `bio:polar_acc`

Decoded from PMD Data notifications where measurement type is accelerometer.

```json
{
  "stream": "bio:polar_acc",
  "sensor_timestamp_ns": 123456789,
  "samples_mg": [
    { "x_mg": 8, "y_mg": -16, "z_mg": 1001 }
  ],
  "receive_unix_ns": 1779630000000000000
}
```

## Clock Notes

Polar PMD frames include a device timestamp. The host should preserve that
timestamp and add its own receive time. Do not overwrite the device timestamp
with local clock time; downstream alignment tools need both.
