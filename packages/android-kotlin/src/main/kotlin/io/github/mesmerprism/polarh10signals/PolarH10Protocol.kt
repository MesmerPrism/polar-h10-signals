package io.github.mesmerprism.polarh10signals

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.UUID

object PolarH10Gatt {
    val HeartRateService: UUID = UUID.fromString("0000180d-0000-1000-8000-00805f9b34fb")
    val HeartRateMeasurement: UUID = UUID.fromString("00002a37-0000-1000-8000-00805f9b34fb")
    val BatteryService: UUID = UUID.fromString("0000180f-0000-1000-8000-00805f9b34fb")
    val BatteryLevel: UUID = UUID.fromString("00002a19-0000-1000-8000-00805f9b34fb")
    val CccdDescriptor: UUID = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")

    val PmdService: UUID = UUID.fromString("fb005c80-02e7-f387-1cad-8acd2d8df0c8")
    val PmdControlPoint: UUID = UUID.fromString("fb005c81-02e7-f387-1cad-8acd2d8df0c8")
    val PmdData: UUID = UUID.fromString("fb005c82-02e7-f387-1cad-8acd2d8df0c8")

    const val PmdMeasurementTypeEcg: Byte = 0x00
    const val PmdMeasurementTypeAcc: Byte = 0x02
}

object PolarH10Streams {
    const val HeartRateRr: String = "bio:polar_hr_rr"
    const val Ecg: String = "bio:polar_ecg"
    const val Acc: String = "bio:polar_acc"
}

enum class PmdStreamKind(val measurementType: Byte) {
    Ecg(PolarH10Gatt.PmdMeasurementTypeEcg),
    Acc(PolarH10Gatt.PmdMeasurementTypeAcc)
}

data class HeartRateReading(
    val bpm: Int,
    val rrIntervalsMs: List<Float>,
    val energyExpended: Int?
)

data class PmdControlResponse(
    val opCode: Int,
    val measurementType: Int,
    val errorCode: Int,
    val payload: ByteArray
) {
    val success: Boolean = errorCode == 0
}

data class PmdSettings(
    val measurementType: Int,
    val sampleRatesHz: List<Int>,
    val resolutionsBits: List<Int>,
    val rangesG: List<Int>,
    val channels: List<Int>
)

data class EcgFrame(
    val sensorTimestampNs: Long,
    val samplesMicrovolts: List<Int>
)

data class AccSample(
    val xMg: Int,
    val yMg: Int,
    val zMg: Int
) {
    fun toG(): FloatArray = floatArrayOf(xMg * 0.001f, yMg * 0.001f, zMg * 0.001f)
}

data class AccFrame(
    val sensorTimestampNs: Long,
    val samplesMg: List<AccSample>
)

sealed class PolarH10SignalEvent {
    data class HeartRateRr(val reading: HeartRateReading) : PolarH10SignalEvent()
    data class Ecg(val frame: EcgFrame) : PolarH10SignalEvent()
    data class Acc(val frame: AccFrame) : PolarH10SignalEvent()
    data class Control(val response: PmdControlResponse) : PolarH10SignalEvent()
}

object PolarH10Protocol {
    private const val OpcodeGetSettings: Byte = 0x01
    private const val OpcodeStartStream: Byte = 0x02
    private const val OpcodeStopStream: Byte = 0x03
    private const val ResponseMarker = 0xF0

    private const val SettingTypeSampleRate = 0x00
    private const val SettingTypeResolution = 0x01
    private const val SettingTypeRange = 0x02
    private const val SettingTypeChannels = 0x04

    private const val PmdHeaderSize = 10
    private const val EcgBytesPerSample = 3
    private const val AccBytesPerUncompressedSample = 6

    fun decodeHeartRateMeasurement(bytes: ByteArray): HeartRateReading? {
        if (bytes.size < 2) return null
        val flags = bytes[0].toUnsignedInt()
        var offset = 1
        val bpm = if ((flags and 0x01) != 0) {
            if (bytes.size < 3) return null
            bytes.readUInt16Le(offset).also { offset += 2 }
        } else {
            bytes[offset++].toUnsignedInt()
        }

        val energy = if ((flags and 0x08) != 0) {
            if (offset + 1 >= bytes.size) return null
            bytes.readUInt16Le(offset).also { offset += 2 }
        } else {
            null
        }

        val rr = mutableListOf<Float>()
        if ((flags and 0x10) != 0) {
            while (offset + 1 < bytes.size) {
                rr += bytes.readUInt16Le(offset) * 1000.0f / 1024.0f
                offset += 2
            }
        }
        return HeartRateReading(bpm, rr, energy)
    }

    fun buildGetSettingsRequest(kind: PmdStreamKind): ByteArray =
        byteArrayOf(OpcodeGetSettings, kind.measurementType)

    fun buildStopRequest(kind: PmdStreamKind): ByteArray =
        byteArrayOf(OpcodeStopStream, kind.measurementType)

    fun buildStartEcgRequest(sampleRate: Int = 130, resolution: Int = 14): ByteArray =
        buildStartRequest(PmdStreamKind.Ecg, sampleRate, resolution, rangeG = null)

    fun buildStartAccRequest(sampleRate: Int = 200, resolution: Int = 16, rangeG: Int = 8): ByteArray =
        buildStartRequest(PmdStreamKind.Acc, sampleRate, resolution, rangeG)

    fun buildStartRequest(
        kind: PmdStreamKind,
        sampleRate: Int,
        resolution: Int,
        rangeG: Int?
    ): ByteArray {
        val bytes = mutableListOf(OpcodeStartStream, kind.measurementType)
        if (kind == PmdStreamKind.Acc && rangeG != null) {
            bytes.addUInt16Tlv(SettingTypeRange, rangeG)
        }
        bytes.addUInt16Tlv(SettingTypeSampleRate, sampleRate)
        bytes.addUInt16Tlv(SettingTypeResolution, resolution)
        if (kind == PmdStreamKind.Ecg && rangeG != null) {
            bytes.addUInt16Tlv(SettingTypeRange, rangeG)
        }
        return bytes.toByteArray()
    }

    fun parseControlResponse(bytes: ByteArray): PmdControlResponse? {
        if (bytes.size < 4 || bytes[0].toUnsignedInt() != ResponseMarker) return null
        return PmdControlResponse(
            opCode = bytes[1].toUnsignedInt(),
            measurementType = bytes[2].toUnsignedInt(),
            errorCode = bytes[3].toUnsignedInt(),
            payload = bytes.copyOfRange(4, bytes.size)
        )
    }

    fun parseSettingsResponse(bytes: ByteArray): PmdSettings? {
        val response = parseControlResponse(bytes) ?: return null
        if (response.opCode != OpcodeGetSettings.toUnsignedInt() || !response.success) return null
        return parseSettingsPayload(response.measurementType, response.payload, 0)
            ?: parseSettingsPayload(response.measurementType, response.payload, 1)
    }

    fun decodePmdDataFrame(bytes: ByteArray): PolarH10SignalEvent? {
        if (bytes.isEmpty()) return null
        return when (bytes[0]) {
            PolarH10Gatt.PmdMeasurementTypeEcg -> decodeEcgFrame(bytes)?.let { PolarH10SignalEvent.Ecg(it) }
            PolarH10Gatt.PmdMeasurementTypeAcc -> decodeAccFrame(bytes)?.let { PolarH10SignalEvent.Acc(it) }
            else -> null
        }
    }

    fun decodeEcgFrame(bytes: ByteArray): EcgFrame? {
        if (bytes.size < PmdHeaderSize || bytes[0] != PolarH10Gatt.PmdMeasurementTypeEcg || bytes[9].toUnsignedInt() != 0x00) {
            return null
        }
        val payloadLength = bytes.size - PmdHeaderSize
        if (payloadLength <= 0 || payloadLength % EcgBytesPerSample != 0) return null

        val samples = mutableListOf<Int>()
        var offset = PmdHeaderSize
        while (offset < bytes.size) {
            samples += bytes.readInt24Le(offset)
            offset += EcgBytesPerSample
        }
        return EcgFrame(bytes.readTimestampNs(), samples)
    }

    fun decodeAccFrame(bytes: ByteArray): AccFrame? {
        if (bytes.size < PmdHeaderSize || bytes[0] != PolarH10Gatt.PmdMeasurementTypeAcc || bytes[9].toUnsignedInt() != 0x01) {
            return null
        }
        val payloadLength = bytes.size - PmdHeaderSize
        if (payloadLength <= 0 || payloadLength % AccBytesPerUncompressedSample != 0) return null

        val samples = mutableListOf<AccSample>()
        var offset = PmdHeaderSize
        while (offset < bytes.size) {
            samples += AccSample(
                xMg = bytes.readInt16Le(offset),
                yMg = bytes.readInt16Le(offset + 2),
                zMg = bytes.readInt16Le(offset + 4)
            )
            offset += AccBytesPerUncompressedSample
        }
        return AccFrame(bytes.readTimestampNs(), samples)
    }

    private fun parseSettingsPayload(measurementType: Int, bytes: ByteArray, startOffset: Int): PmdSettings? {
        if (bytes.size <= startOffset) return null
        val sampleRates = mutableListOf<Int>()
        val resolutions = mutableListOf<Int>()
        val ranges = mutableListOf<Int>()
        val channels = mutableListOf<Int>()
        var offset = startOffset
        while (offset + 1 < bytes.size) {
            val settingType = bytes[offset++].toUnsignedInt()
            val count = bytes[offset++].toUnsignedInt()
            if (offset + count * 2 > bytes.size) return null
            repeat(count) {
                val value = bytes.readUInt16Le(offset)
                offset += 2
                when (settingType) {
                    SettingTypeSampleRate -> sampleRates += value
                    SettingTypeResolution -> resolutions += value
                    SettingTypeRange -> ranges += value
                    SettingTypeChannels -> channels += value
                }
            }
        }
        if (sampleRates.isEmpty() && resolutions.isEmpty() && ranges.isEmpty() && channels.isEmpty()) return null
        return PmdSettings(measurementType, sampleRates, resolutions, ranges, channels)
    }
}

private fun MutableList<Byte>.addUInt16Tlv(settingType: Int, value: Int) {
    add(settingType.toByte())
    add(0x01.toByte())
    add((value and 0xff).toByte())
    add(((value shr 8) and 0xff).toByte())
}

private fun Byte.toUnsignedInt(): Int = toInt() and 0xff

private fun ByteArray.readUInt16Le(offset: Int): Int =
    this[offset].toUnsignedInt() or (this[offset + 1].toUnsignedInt() shl 8)

private fun ByteArray.readInt16Le(offset: Int): Int =
    readUInt16Le(offset).toShort().toInt()

private fun ByteArray.readInt24Le(offset: Int): Int {
    var raw = this[offset].toUnsignedInt() or
        (this[offset + 1].toUnsignedInt() shl 8) or
        (this[offset + 2].toUnsignedInt() shl 16)
    if ((raw and 0x0080_0000) != 0) {
        raw = raw or -0x0100_0000
    }
    return raw
}

private fun ByteArray.readTimestampNs(): Long =
    ByteBuffer.wrap(this, 1, 8).order(ByteOrder.LITTLE_ENDIAN).long
