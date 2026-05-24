namespace PolarH10.Signals;

/// <summary>
/// Standard BLE and Polar PMD UUIDs used by Polar H10 signal integrations.
/// Source trail: docs/protocol-sources.md and the public PolarH10 GATT map.
/// </summary>
public static class PolarH10Gatt
{
    public const string HeartRateService = "0000180d-0000-1000-8000-00805f9b34fb";
    public const string HeartRateMeasurement = "00002a37-0000-1000-8000-00805f9b34fb";
    public const string BatteryService = "0000180f-0000-1000-8000-00805f9b34fb";
    public const string BatteryLevel = "00002a19-0000-1000-8000-00805f9b34fb";
    public const string CccdDescriptor = "00002902-0000-1000-8000-00805f9b34fb";

    public const string PmdService = "fb005c80-02e7-f387-1cad-8acd2d8df0c8";
    public const string PmdControlPoint = "fb005c81-02e7-f387-1cad-8acd2d8df0c8";
    public const string PmdData = "fb005c82-02e7-f387-1cad-8acd2d8df0c8";

    public const byte PmdMeasurementTypeEcg = 0x00;
    public const byte PmdMeasurementTypeAcc = 0x02;

    public const byte PmdSettingTypeSampleRate = 0x00;
    public const byte PmdSettingTypeResolution = 0x01;
    public const byte PmdSettingTypeRange = 0x02;
    public const byte PmdSettingTypeChannels = 0x04;
}

public static class PolarH10Streams
{
    public const string HeartRateRr = "bio:polar_hr_rr";
    public const string Ecg = "bio:polar_ecg";
    public const string Acc = "bio:polar_acc";
}

public enum SensorContact
{
    NotSupported,
    SupportedNotDetected,
    SupportedDetected,
    Unknown
}

public readonly record struct HeartRateReading(
    ushort Bpm,
    IReadOnlyList<float> RrIntervalsMs,
    ushort? EnergyExpended,
    SensorContact SensorContact);

public enum PmdStreamKind
{
    Ecg,
    Acc
}

public readonly record struct PmdStreamSettings(
    ushort SampleRateHz,
    ushort ResolutionBits,
    ushort? RangeG = null,
    byte? Channels = null)
{
    public static PmdStreamSettings H10EcgDefault => new(130, 14);
    public static PmdStreamSettings H10AccDefault => new(200, 16, 8);
}

public sealed record PmdControlResponse(
    byte OpCode,
    byte MeasurementType,
    byte ErrorCode,
    byte[] Payload)
{
    public bool Success => ErrorCode == 0;
}

public sealed record PmdSettings(
    byte MeasurementType,
    IReadOnlyList<ushort> SampleRatesHz,
    IReadOnlyList<ushort> ResolutionsBits,
    IReadOnlyList<ushort> RangesG,
    IReadOnlyList<ushort> Channels);

public sealed record EcgFrame(ulong SensorTimestampNs, IReadOnlyList<int> SamplesMicrovolts);

public readonly record struct AccSample(short Xmg, short Ymg, short Zmg)
{
    public float[] ToG() => [Xmg * 0.001f, Ymg * 0.001f, Zmg * 0.001f];
}

public sealed record AccFrame(ulong SensorTimestampNs, IReadOnlyList<AccSample> SamplesMg);

public abstract record PmdDataFrame(ulong SensorTimestampNs)
{
    public sealed record Ecg(EcgFrame Frame) : PmdDataFrame(Frame.SensorTimestampNs);
    public sealed record Acc(AccFrame Frame) : PmdDataFrame(Frame.SensorTimestampNs);
}

public static class PolarH10Protocol
{
    private const byte OpcodeGetSettings = 0x01;
    private const byte OpcodeStartStream = 0x02;
    private const byte OpcodeStopStream = 0x03;
    private const byte ResponseMarker = 0xf0;

    private const int PmdHeaderSize = 10;
    private const int EcgBytesPerSample = 3;
    private const int AccBytesPerUncompressedSample = 6;

    public static HeartRateReading DecodeHeartRateMeasurement(ReadOnlySpan<byte> payload)
    {
        if (payload.Length < 2)
        {
            throw new ArgumentException("Heart Rate Measurement payload is too short.", nameof(payload));
        }

        byte flags = payload[0];
        int offset = 1;
        ushort bpm;
        if ((flags & 0x01) != 0)
        {
            RequireLength(payload, offset + 2, nameof(payload));
            bpm = ReadUInt16Le(payload, offset);
            offset += 2;
        }
        else
        {
            bpm = payload[offset++];
        }

        ushort? energyExpended = null;
        if ((flags & 0x08) != 0)
        {
            RequireLength(payload, offset + 2, nameof(payload));
            energyExpended = ReadUInt16Le(payload, offset);
            offset += 2;
        }

        var rrIntervals = new List<float>();
        if ((flags & 0x10) != 0)
        {
            while (offset + 1 < payload.Length)
            {
                rrIntervals.Add(ReadUInt16Le(payload, offset) * 1000.0f / 1024.0f);
                offset += 2;
            }
        }

        return new HeartRateReading(
            bpm,
            rrIntervals,
            energyExpended,
            DecodeSensorContact(flags));
    }

    public static byte[] BuildGetSettingsRequest(PmdStreamKind kind) =>
        [OpcodeGetSettings, MeasurementType(kind)];

    public static byte[] BuildStopRequest(PmdStreamKind kind) =>
        [OpcodeStopStream, MeasurementType(kind)];

    public static byte[] BuildStartEcgRequest() =>
        BuildStartRequest(PmdStreamKind.Ecg, PmdStreamSettings.H10EcgDefault);

    public static byte[] BuildStartAccRequest() =>
        BuildStartRequest(PmdStreamKind.Acc, PmdStreamSettings.H10AccDefault);

    /// <summary>
    /// Build a PMD start request. ACC emits range before sample rate, matching
    /// the PolarH10 Windows command builder and current Android smoke path.
    /// </summary>
    public static byte[] BuildStartRequest(PmdStreamKind kind, PmdStreamSettings settings)
    {
        var request = new List<byte>
        {
            OpcodeStartStream,
            MeasurementType(kind)
        };

        if (kind == PmdStreamKind.Acc && settings.RangeG is { } accRange)
        {
            PushUInt16Tlv(request, PolarH10Gatt.PmdSettingTypeRange, accRange);
        }

        PushUInt16Tlv(request, PolarH10Gatt.PmdSettingTypeSampleRate, settings.SampleRateHz);
        PushUInt16Tlv(request, PolarH10Gatt.PmdSettingTypeResolution, settings.ResolutionBits);

        if (kind == PmdStreamKind.Ecg && settings.RangeG is { } ecgRange)
        {
            PushUInt16Tlv(request, PolarH10Gatt.PmdSettingTypeRange, ecgRange);
        }

        if (settings.Channels is { } channels)
        {
            request.Add(PolarH10Gatt.PmdSettingTypeChannels);
            request.Add(0x01);
            request.Add(channels);
        }

        return request.ToArray();
    }

    public static PmdControlResponse ParseControlResponse(ReadOnlySpan<byte> payload)
    {
        RequireLength(payload, 4, nameof(payload));
        if (payload[0] != ResponseMarker)
        {
            throw new ArgumentException("PMD response marker was not 0xf0.", nameof(payload));
        }

        return new PmdControlResponse(
            payload[1],
            payload[2],
            payload[3],
            payload[4..].ToArray());
    }

    public static PmdSettings ParseSettingsResponse(ReadOnlySpan<byte> payload)
    {
        PmdControlResponse response = ParseControlResponse(payload);
        if (response.OpCode != OpcodeGetSettings || !response.Success)
        {
            throw new ArgumentException("Payload is not a successful get-settings response.", nameof(payload));
        }

        if (TryParseSettings(response.MeasurementType, response.Payload, out PmdSettings? parsed) && parsed is not null)
        {
            return parsed;
        }

        ReadOnlySpan<byte> shifted = response.Payload.Length > 0
            ? response.Payload.AsSpan(1)
            : ReadOnlySpan<byte>.Empty;
        if (TryParseSettings(response.MeasurementType, shifted, out parsed) && parsed is not null)
        {
            return parsed;
        }

        throw new ArgumentException("PMD settings TLV payload could not be parsed.", nameof(payload));
    }

    public static PmdDataFrame DecodePmdDataFrame(ReadOnlySpan<byte> payload)
    {
        RequireLength(payload, 1, nameof(payload));
        return payload[0] switch
        {
            PolarH10Gatt.PmdMeasurementTypeEcg => new PmdDataFrame.Ecg(DecodeEcgFrame(payload)),
            PolarH10Gatt.PmdMeasurementTypeAcc => new PmdDataFrame.Acc(DecodeAccFrame(payload)),
            _ => throw new ArgumentException("Unsupported PMD measurement type.", nameof(payload))
        };
    }

    public static EcgFrame DecodeEcgFrame(ReadOnlySpan<byte> payload)
    {
        ValidatePmdHeader(payload, PolarH10Gatt.PmdMeasurementTypeEcg, nameof(payload));
        if (payload[9] != 0x00)
        {
            throw new ArgumentException("Only uncompressed ECG PMD frame type 0 is supported.", nameof(payload));
        }

        ReadOnlySpan<byte> data = payload[PmdHeaderSize..];
        if (data.Length % EcgBytesPerSample != 0)
        {
            throw new ArgumentException("Bad ECG PMD frame length.", nameof(payload));
        }

        var samples = new int[data.Length / EcgBytesPerSample];
        int sampleIndex = 0;
        for (int offset = 0; offset < data.Length; offset += EcgBytesPerSample)
        {
            samples[sampleIndex++] = ReadInt24Le(data[offset..(offset + EcgBytesPerSample)]);
        }

        return new EcgFrame(ReadTimestampNs(payload), samples);
    }

    public static AccFrame DecodeAccFrame(ReadOnlySpan<byte> payload)
    {
        ValidatePmdHeader(payload, PolarH10Gatt.PmdMeasurementTypeAcc, nameof(payload));
        if (payload[9] != 0x01)
        {
            throw new ArgumentException("Only uncompressed ACC PMD frame type 1 is supported.", nameof(payload));
        }

        ReadOnlySpan<byte> data = payload[PmdHeaderSize..];
        if (data.Length % AccBytesPerUncompressedSample != 0)
        {
            throw new ArgumentException("Bad ACC PMD frame length.", nameof(payload));
        }

        var samples = new AccSample[data.Length / AccBytesPerUncompressedSample];
        int sampleIndex = 0;
        for (int offset = 0; offset < data.Length; offset += AccBytesPerUncompressedSample)
        {
            samples[sampleIndex++] = new AccSample(
                (short)ReadUInt16Le(data, offset),
                (short)ReadUInt16Le(data, offset + 2),
                (short)ReadUInt16Le(data, offset + 4));
        }

        return new AccFrame(ReadTimestampNs(payload), samples);
    }

    private static byte MeasurementType(PmdStreamKind kind) =>
        kind switch
        {
            PmdStreamKind.Ecg => PolarH10Gatt.PmdMeasurementTypeEcg,
            PmdStreamKind.Acc => PolarH10Gatt.PmdMeasurementTypeAcc,
            _ => throw new ArgumentOutOfRangeException(nameof(kind), kind, null)
        };

    private static SensorContact DecodeSensorContact(byte flags) =>
        ((flags >> 1) & 0b11) switch
        {
            0b00 => SensorContact.NotSupported,
            0b10 => SensorContact.SupportedNotDetected,
            0b11 => SensorContact.SupportedDetected,
            _ => SensorContact.Unknown
        };

    private static void PushUInt16Tlv(List<byte> request, byte settingType, ushort value)
    {
        request.Add(settingType);
        request.Add(0x01);
        request.Add((byte)(value & 0xff));
        request.Add((byte)((value >> 8) & 0xff));
    }

    private static bool TryParseSettings(byte measurementType, ReadOnlySpan<byte> payload, out PmdSettings? parsed)
    {
        var sampleRates = new List<ushort>();
        var resolutions = new List<ushort>();
        var ranges = new List<ushort>();
        var channels = new List<ushort>();
        int offset = 0;

        while (offset + 1 < payload.Length)
        {
            byte settingType = payload[offset++];
            int count = payload[offset++];
            if (offset + count * 2 > payload.Length)
            {
                parsed = null;
                return false;
            }

            for (int i = 0; i < count; i++)
            {
                ushort value = ReadUInt16Le(payload, offset);
                offset += 2;
                switch (settingType)
                {
                    case PolarH10Gatt.PmdSettingTypeSampleRate:
                        sampleRates.Add(value);
                        break;
                    case PolarH10Gatt.PmdSettingTypeResolution:
                        resolutions.Add(value);
                        break;
                    case PolarH10Gatt.PmdSettingTypeRange:
                        ranges.Add(value);
                        break;
                    case PolarH10Gatt.PmdSettingTypeChannels:
                        channels.Add(value);
                        break;
                }
            }
        }

        if (sampleRates.Count == 0 && resolutions.Count == 0 && ranges.Count == 0 && channels.Count == 0)
        {
            parsed = null;
            return false;
        }

        parsed = new PmdSettings(measurementType, sampleRates, resolutions, ranges, channels);
        return true;
    }

    private static void ValidatePmdHeader(ReadOnlySpan<byte> payload, byte measurementType, string paramName)
    {
        RequireLength(payload, PmdHeaderSize, paramName);
        if (payload[0] != measurementType)
        {
            throw new ArgumentException("Unexpected PMD measurement type.", paramName);
        }
    }

    private static ulong ReadTimestampNs(ReadOnlySpan<byte> payload)
    {
        RequireLength(payload, 9, nameof(payload));
        ulong value = 0;
        for (int i = 0; i < 8; i++)
        {
            value |= (ulong)payload[1 + i] << (8 * i);
        }
        return value;
    }

    private static ushort ReadUInt16Le(ReadOnlySpan<byte> payload, int offset)
    {
        RequireLength(payload, offset + 2, nameof(payload));
        return (ushort)(payload[offset] | (payload[offset + 1] << 8));
    }

    private static int ReadInt24Le(ReadOnlySpan<byte> bytes)
    {
        int raw = bytes[0] | (bytes[1] << 8) | (bytes[2] << 16);
        if ((raw & 0x0080_0000) != 0)
        {
            raw |= unchecked((int)0xff00_0000);
        }
        return raw;
    }

    private static void RequireLength(ReadOnlySpan<byte> payload, int required, string paramName)
    {
        if (payload.Length < required)
        {
            throw new ArgumentException($"Payload must contain at least {required} bytes.", paramName);
        }
    }
}
