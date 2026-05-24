//! Minimal Polar H10 signal protocol helpers.
//!
//! This crate deliberately does not open BLE devices, request Android
//! permissions, publish LSL streams, or manage app storage. Host apps pass raw
//! GATT payload bytes into these decoders and write the command bytes returned
//! by the PMD builders.
//!
//! Source trail:
//! - `docs/protocol-sources.md` in this repository
//! - PolarH10 protocol notes: <https://mesmerprism.github.io/PolarH10/reference/protocol/overview.html>
//! - Polar BLE SDK: <https://github.com/polarofficial/polar-ble-sdk>

/// Standard Heart Rate Service UUID.
pub const HEART_RATE_SERVICE_UUID: &str = "0000180d-0000-1000-8000-00805f9b34fb";

/// Standard Heart Rate Measurement characteristic UUID.
pub const HEART_RATE_MEASUREMENT_UUID: &str = "00002a37-0000-1000-8000-00805f9b34fb";

/// Standard Battery Service UUID.
pub const BATTERY_SERVICE_UUID: &str = "0000180f-0000-1000-8000-00805f9b34fb";

/// Standard Battery Level characteristic UUID.
pub const BATTERY_LEVEL_UUID: &str = "00002a19-0000-1000-8000-00805f9b34fb";

/// Standard Client Characteristic Configuration Descriptor UUID.
pub const CCCD_DESCRIPTOR_UUID: &str = "00002902-0000-1000-8000-00805f9b34fb";

/// Polar Measurement Data service UUID.
pub const PMD_SERVICE_UUID: &str = "fb005c80-02e7-f387-1cad-8acd2d8df0c8";

/// Polar PMD control point characteristic UUID.
pub const PMD_CONTROL_POINT_UUID: &str = "fb005c81-02e7-f387-1cad-8acd2d8df0c8";

/// Polar PMD data characteristic UUID.
pub const PMD_DATA_UUID: &str = "fb005c82-02e7-f387-1cad-8acd2d8df0c8";

/// Broker/event stream name for decoded standard HR/RR notifications.
pub const STREAM_POLAR_HR_RR: &str = "bio:polar_hr_rr";

/// Broker/event stream name for decoded PMD ECG frames.
pub const STREAM_POLAR_ECG: &str = "bio:polar_ecg";

/// Broker/event stream name for decoded PMD accelerometer frames.
pub const STREAM_POLAR_ACC: &str = "bio:polar_acc";

const PMD_OPCODE_GET_SETTINGS: u8 = 0x01;
const PMD_OPCODE_START_STREAM: u8 = 0x02;
const PMD_OPCODE_STOP_STREAM: u8 = 0x03;
const PMD_RESPONSE_MARKER: u8 = 0xf0;

const PMD_MEASUREMENT_TYPE_ECG: u8 = 0x00;
const PMD_MEASUREMENT_TYPE_ACC: u8 = 0x02;

const PMD_SETTING_TYPE_SAMPLE_RATE: u8 = 0x00;
const PMD_SETTING_TYPE_RESOLUTION: u8 = 0x01;
const PMD_SETTING_TYPE_RANGE: u8 = 0x02;
const PMD_SETTING_TYPE_CHANNELS: u8 = 0x04;

const PMD_HEADER_SIZE: usize = 10;
const ECG_BYTES_PER_SAMPLE: usize = 3;
const ACC_BYTES_PER_UNCOMPRESSED_SAMPLE: usize = 6;

/// Decoding error for Polar H10 payloads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PolarH10Error {
    EmptyPayload,
    PayloadTooShort {
        expected_at_least: usize,
        actual: usize,
    },
    UnexpectedMeasurementType {
        expected: u8,
        actual: u8,
    },
    UnsupportedFrameType(u8),
    BadFrameLength {
        frame: &'static str,
        payload_length: usize,
        bytes_per_sample: usize,
    },
    BadSettingsResponse,
}

/// Standard BLE Heart Rate Measurement contact status.
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SensorContact {
    NotSupported,
    SupportedNotDetected,
    SupportedDetected,
    Unknown,
}

/// Decoded standard BLE Heart Rate Measurement payload.
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[derive(Clone, Debug, PartialEq)]
pub struct HeartRateReading {
    pub bpm: u16,
    pub rr_intervals_ms: Vec<f32>,
    pub energy_expended: Option<u16>,
    pub sensor_contact: SensorContact,
}

/// Decode the standard BLE Heart Rate Measurement characteristic payload.
///
/// The RR interval unit is 1/1024 second; this function returns milliseconds.
pub fn decode_heart_rate_measurement(payload: &[u8]) -> Result<HeartRateReading, PolarH10Error> {
    if payload.is_empty() {
        return Err(PolarH10Error::EmptyPayload);
    }
    if payload.len() < 2 {
        return Err(PolarH10Error::PayloadTooShort {
            expected_at_least: 2,
            actual: payload.len(),
        });
    }

    let flags = payload[0];
    let mut offset = 1;
    let bpm = if (flags & 0x01) != 0 {
        let value = read_u16_le(payload, offset)?;
        offset += 2;
        value
    } else {
        let value = payload[offset] as u16;
        offset += 1;
        value
    };

    let energy_expended = if (flags & 0x08) != 0 {
        let value = read_u16_le(payload, offset)?;
        offset += 2;
        Some(value)
    } else {
        None
    };

    let rr_intervals_ms = if (flags & 0x10) != 0 {
        let mut intervals = Vec::new();
        while offset + 1 < payload.len() {
            intervals.push(read_u16_le(payload, offset)? as f32 * 1000.0 / 1024.0);
            offset += 2;
        }
        intervals
    } else {
        Vec::new()
    };

    Ok(HeartRateReading {
        bpm,
        rr_intervals_ms,
        energy_expended,
        sensor_contact: decode_sensor_contact(flags),
    })
}

/// PMD stream kind supported by this package.
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PmdStreamKind {
    Ecg,
    Acc,
}

impl PmdStreamKind {
    pub const fn measurement_type(self) -> u8 {
        match self {
            Self::Ecg => PMD_MEASUREMENT_TYPE_ECG,
            Self::Acc => PMD_MEASUREMENT_TYPE_ACC,
        }
    }
}

/// PMD stream settings used by start-command builders.
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PmdStreamSettings {
    pub sample_rate_hz: u16,
    pub resolution_bits: u16,
    pub range_g: Option<u16>,
    pub channels: Option<u8>,
}

impl PmdStreamSettings {
    /// H10 ECG default used by the PolarH10 Windows command builder.
    pub const fn h10_ecg_default() -> Self {
        Self {
            sample_rate_hz: 130,
            resolution_bits: 14,
            range_g: None,
            channels: None,
        }
    }

    /// H10 ACC default used by current Rusty XR and Android smoke paths.
    pub const fn h10_acc_default() -> Self {
        Self {
            sample_rate_hz: 200,
            resolution_bits: 16,
            range_g: Some(8),
            channels: None,
        }
    }
}

/// Build a PMD "get settings" command for the PMD Control Point characteristic.
pub fn build_get_settings_request(kind: PmdStreamKind) -> Vec<u8> {
    vec![PMD_OPCODE_GET_SETTINGS, kind.measurement_type()]
}

/// Build a PMD "stop stream" command for the PMD Control Point characteristic.
pub fn build_stop_request(kind: PmdStreamKind) -> Vec<u8> {
    vec![PMD_OPCODE_STOP_STREAM, kind.measurement_type()]
}

/// Build a PMD ECG start command.
pub fn build_start_ecg_request() -> Vec<u8> {
    build_start_request(PmdStreamKind::Ecg, PmdStreamSettings::h10_ecg_default())
}

/// Build a PMD ACC start command.
pub fn build_start_acc_request() -> Vec<u8> {
    build_start_request(PmdStreamKind::Acc, PmdStreamSettings::h10_acc_default())
}

/// Build a generic PMD start command.
///
/// Source note: ACC TLVs are emitted range, sample rate, resolution to match the
/// PolarH10 Windows command builder and the Rusty XR Android PMD smoke path.
pub fn build_start_request(kind: PmdStreamKind, settings: PmdStreamSettings) -> Vec<u8> {
    let mut request = vec![PMD_OPCODE_START_STREAM, kind.measurement_type()];

    if kind == PmdStreamKind::Acc {
        if let Some(range_g) = settings.range_g {
            push_u16_tlv(&mut request, PMD_SETTING_TYPE_RANGE, range_g);
        }
    }

    push_u16_tlv(
        &mut request,
        PMD_SETTING_TYPE_SAMPLE_RATE,
        settings.sample_rate_hz,
    );
    push_u16_tlv(
        &mut request,
        PMD_SETTING_TYPE_RESOLUTION,
        settings.resolution_bits,
    );

    if kind == PmdStreamKind::Ecg {
        if let Some(range_g) = settings.range_g {
            push_u16_tlv(&mut request, PMD_SETTING_TYPE_RANGE, range_g);
        }
    }

    if let Some(channels) = settings.channels {
        request.extend_from_slice(&[PMD_SETTING_TYPE_CHANNELS, 0x01, channels]);
    }

    request
}

/// PMD control-point response.
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PmdControlResponse {
    pub op_code: u8,
    pub measurement_type: u8,
    pub error_code: u8,
    pub payload: Vec<u8>,
}

impl PmdControlResponse {
    pub const fn success(&self) -> bool {
        self.error_code == 0
    }
}

/// Parse a PMD Control Point response indication.
pub fn parse_control_response(payload: &[u8]) -> Result<PmdControlResponse, PolarH10Error> {
    if payload.len() < 4 {
        return Err(PolarH10Error::PayloadTooShort {
            expected_at_least: 4,
            actual: payload.len(),
        });
    }
    if payload[0] != PMD_RESPONSE_MARKER {
        return Err(PolarH10Error::BadSettingsResponse);
    }

    Ok(PmdControlResponse {
        op_code: payload[1],
        measurement_type: payload[2],
        error_code: payload[3],
        payload: payload[4..].to_vec(),
    })
}

/// Parsed PMD settings response.
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PmdSettings {
    pub measurement_type: u8,
    pub sample_rates_hz: Vec<u16>,
    pub resolutions_bits: Vec<u16>,
    pub ranges_g: Vec<u16>,
    pub channels: Vec<u16>,
}

/// Parse a PMD get-settings response.
///
/// Some observed firmware payloads begin settings at byte offset 4 and others
/// insert an extra byte before the TLV payload. This parser tries both.
pub fn parse_settings_response(payload: &[u8]) -> Result<PmdSettings, PolarH10Error> {
    let response = parse_control_response(payload)?;
    if response.op_code != PMD_OPCODE_GET_SETTINGS || !response.success() {
        return Err(PolarH10Error::BadSettingsResponse);
    }

    parse_settings_tlvs(response.measurement_type, &response.payload).or_else(|_| {
        parse_settings_tlvs(
            response.measurement_type,
            response.payload.get(1..).unwrap_or(&[]),
        )
    })
}

/// Decoded Polar PMD ECG frame.
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EcgFrame {
    pub sensor_timestamp_ns: u64,
    pub samples_microvolts: Vec<i32>,
}

/// A single accelerometer sample in milli-g.
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccSample {
    pub x_mg: i16,
    pub y_mg: i16,
    pub z_mg: i16,
}

impl AccSample {
    pub const fn to_g(self) -> [f32; 3] {
        [
            self.x_mg as f32 * 0.001,
            self.y_mg as f32 * 0.001,
            self.z_mg as f32 * 0.001,
        ]
    }
}

/// Decoded Polar PMD accelerometer frame.
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccFrame {
    pub sensor_timestamp_ns: u64,
    pub samples_mg: Vec<AccSample>,
}

/// Decoded PMD data frame.
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PmdDataFrame {
    Ecg(EcgFrame),
    Acc(AccFrame),
}

/// Decode a PMD Data notification by measurement type.
pub fn decode_pmd_data_frame(payload: &[u8]) -> Result<PmdDataFrame, PolarH10Error> {
    if payload.is_empty() {
        return Err(PolarH10Error::EmptyPayload);
    }
    match payload[0] {
        PMD_MEASUREMENT_TYPE_ECG => decode_ecg_pmd_frame(payload).map(PmdDataFrame::Ecg),
        PMD_MEASUREMENT_TYPE_ACC => decode_acc_pmd_frame(payload).map(PmdDataFrame::Acc),
        other => Err(PolarH10Error::UnexpectedMeasurementType {
            expected: PMD_MEASUREMENT_TYPE_ECG,
            actual: other,
        }),
    }
}

/// Decode an uncompressed PMD ECG frame.
pub fn decode_ecg_pmd_frame(payload: &[u8]) -> Result<EcgFrame, PolarH10Error> {
    validate_pmd_header(payload, PMD_MEASUREMENT_TYPE_ECG)?;
    let frame_type = payload[9];
    if frame_type != 0x00 {
        return Err(PolarH10Error::UnsupportedFrameType(frame_type));
    }
    let data = &payload[PMD_HEADER_SIZE..];
    if !data.len().is_multiple_of(ECG_BYTES_PER_SAMPLE) {
        return Err(PolarH10Error::BadFrameLength {
            frame: "ecg",
            payload_length: data.len(),
            bytes_per_sample: ECG_BYTES_PER_SAMPLE,
        });
    }

    Ok(EcgFrame {
        sensor_timestamp_ns: read_pmd_timestamp_ns(payload)?,
        samples_microvolts: data
            .chunks_exact(ECG_BYTES_PER_SAMPLE)
            .map(read_i24_le)
            .collect(),
    })
}

/// Decode an uncompressed PMD accelerometer frame.
///
/// Compressed ACC delta frames are intentionally rejected until the compressed
/// format is covered by source-linked fixtures in this repo.
pub fn decode_acc_pmd_frame(payload: &[u8]) -> Result<AccFrame, PolarH10Error> {
    validate_pmd_header(payload, PMD_MEASUREMENT_TYPE_ACC)?;
    let frame_type = payload[9];
    if frame_type != 0x01 {
        return Err(PolarH10Error::UnsupportedFrameType(frame_type));
    }
    let data = &payload[PMD_HEADER_SIZE..];
    if !data.len().is_multiple_of(ACC_BYTES_PER_UNCOMPRESSED_SAMPLE) {
        return Err(PolarH10Error::BadFrameLength {
            frame: "acc",
            payload_length: data.len(),
            bytes_per_sample: ACC_BYTES_PER_UNCOMPRESSED_SAMPLE,
        });
    }

    Ok(AccFrame {
        sensor_timestamp_ns: read_pmd_timestamp_ns(payload)?,
        samples_mg: data
            .chunks_exact(ACC_BYTES_PER_UNCOMPRESSED_SAMPLE)
            .map(|chunk| AccSample {
                x_mg: i16::from_le_bytes([chunk[0], chunk[1]]),
                y_mg: i16::from_le_bytes([chunk[2], chunk[3]]),
                z_mg: i16::from_le_bytes([chunk[4], chunk[5]]),
            })
            .collect(),
    })
}

fn decode_sensor_contact(flags: u8) -> SensorContact {
    match (flags >> 1) & 0b11 {
        0b00 => SensorContact::NotSupported,
        0b10 => SensorContact::SupportedNotDetected,
        0b11 => SensorContact::SupportedDetected,
        _ => SensorContact::Unknown,
    }
}

fn validate_pmd_header(payload: &[u8], expected_type: u8) -> Result<(), PolarH10Error> {
    if payload.len() < PMD_HEADER_SIZE {
        return Err(PolarH10Error::PayloadTooShort {
            expected_at_least: PMD_HEADER_SIZE,
            actual: payload.len(),
        });
    }
    if payload[0] != expected_type {
        return Err(PolarH10Error::UnexpectedMeasurementType {
            expected: expected_type,
            actual: payload[0],
        });
    }
    Ok(())
}

fn read_pmd_timestamp_ns(payload: &[u8]) -> Result<u64, PolarH10Error> {
    if payload.len() < 9 {
        return Err(PolarH10Error::PayloadTooShort {
            expected_at_least: 9,
            actual: payload.len(),
        });
    }
    Ok(u64::from_le_bytes([
        payload[1], payload[2], payload[3], payload[4], payload[5], payload[6], payload[7],
        payload[8],
    ]))
}

fn read_u16_le(payload: &[u8], offset: usize) -> Result<u16, PolarH10Error> {
    if offset + 1 >= payload.len() {
        return Err(PolarH10Error::PayloadTooShort {
            expected_at_least: offset + 2,
            actual: payload.len(),
        });
    }
    Ok(u16::from_le_bytes([payload[offset], payload[offset + 1]]))
}

fn read_i24_le(chunk: &[u8]) -> i32 {
    let raw = (chunk[0] as i32) | ((chunk[1] as i32) << 8) | ((chunk[2] as i32) << 16);
    if (raw & 0x0080_0000) != 0 {
        raw | !0x00ff_ffff
    } else {
        raw
    }
}

fn push_u16_tlv(request: &mut Vec<u8>, setting_type: u8, value: u16) {
    request.extend_from_slice(&[
        setting_type,
        0x01,
        (value & 0xff) as u8,
        ((value >> 8) & 0xff) as u8,
    ]);
}

fn parse_settings_tlvs(measurement_type: u8, bytes: &[u8]) -> Result<PmdSettings, PolarH10Error> {
    if bytes.is_empty() {
        return Err(PolarH10Error::BadSettingsResponse);
    }
    let mut settings = PmdSettings {
        measurement_type,
        ..PmdSettings::default()
    };
    let mut offset = 0;
    while offset + 1 < bytes.len() {
        let setting_type = bytes[offset];
        let count = bytes[offset + 1] as usize;
        offset += 2;
        if offset + count * 2 > bytes.len() {
            return Err(PolarH10Error::BadSettingsResponse);
        }
        for _ in 0..count {
            let value = read_u16_le(bytes, offset)?;
            offset += 2;
            match setting_type {
                PMD_SETTING_TYPE_SAMPLE_RATE => settings.sample_rates_hz.push(value),
                PMD_SETTING_TYPE_RESOLUTION => settings.resolutions_bits.push(value),
                PMD_SETTING_TYPE_RANGE => settings.ranges_g.push(value),
                PMD_SETTING_TYPE_CHANNELS => settings.channels.push(value),
                _ => {}
            }
        }
    }

    if settings.sample_rates_hz.is_empty()
        && settings.resolutions_bits.is_empty()
        && settings.ranges_g.is_empty()
        && settings.channels.is_empty()
    {
        Err(PolarH10Error::BadSettingsResponse)
    } else {
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_heart_rate_and_rr_intervals() {
        let payload = [0x10, 60, 0x20, 0x03, 0x00, 0x04];
        let reading = decode_heart_rate_measurement(&payload).unwrap();

        assert_eq!(reading.bpm, 60);
        assert_eq!(reading.rr_intervals_ms, vec![781.25, 1000.0]);
        assert_eq!(reading.energy_expended, None);
    }

    #[test]
    fn builds_pmd_commands() {
        assert_eq!(build_get_settings_request(PmdStreamKind::Ecg), [0x01, 0x00]);
        assert_eq!(build_get_settings_request(PmdStreamKind::Acc), [0x01, 0x02]);
        assert_eq!(build_stop_request(PmdStreamKind::Ecg), [0x03, 0x00]);

        assert_eq!(
            build_start_ecg_request(),
            [0x02, 0x00, 0x00, 0x01, 0x82, 0x00, 0x01, 0x01, 0x0e, 0x00]
        );
        assert_eq!(
            build_start_acc_request(),
            [0x02, 0x02, 0x02, 0x01, 0x08, 0x00, 0x00, 0x01, 0xc8, 0x00, 0x01, 0x01, 0x10, 0x00]
        );
    }

    #[test]
    fn parses_pmd_settings_response() {
        let payload = [
            0xf0, 0x01, 0x02, 0x00, 0x02, 0x01, 0x08, 0x00, 0x00, 0x02, 0x19, 0x00, 0xc8, 0x00,
            0x01, 0x01, 0x10, 0x00,
        ];
        let settings = parse_settings_response(&payload).unwrap();

        assert_eq!(settings.measurement_type, PMD_MEASUREMENT_TYPE_ACC);
        assert_eq!(settings.ranges_g, vec![8]);
        assert_eq!(settings.sample_rates_hz, vec![25, 200]);
        assert_eq!(settings.resolutions_bits, vec![16]);
    }

    #[test]
    fn decodes_ecg_frame() {
        let payload = [
            PMD_MEASUREMENT_TYPE_ECG,
            1,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x00,
            0x01,
            0x00,
            0x00,
            0xff,
            0xff,
            0xff,
        ];
        let frame = decode_ecg_pmd_frame(&payload).unwrap();

        assert_eq!(frame.sensor_timestamp_ns, 1);
        assert_eq!(frame.samples_microvolts, vec![1, -1]);
    }

    #[test]
    fn decodes_acc_frame() {
        let payload = [
            PMD_MEASUREMENT_TYPE_ACC,
            2,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x01,
            0x01,
            0x00,
            0xfe,
            0xff,
            0x10,
            0x27,
        ];
        let frame = decode_acc_pmd_frame(&payload).unwrap();

        assert_eq!(frame.sensor_timestamp_ns, 2);
        assert_eq!(
            frame.samples_mg,
            vec![AccSample {
                x_mg: 1,
                y_mg: -2,
                z_mg: 10000
            }]
        );
    }
}
