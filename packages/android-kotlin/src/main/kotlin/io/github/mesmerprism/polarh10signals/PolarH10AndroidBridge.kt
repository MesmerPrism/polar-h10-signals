package io.github.mesmerprism.polarh10signals

import android.annotation.SuppressLint
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor

data class PolarH10Characteristics(
    val heartRateMeasurement: BluetoothGattCharacteristic?,
    val pmdControlPoint: BluetoothGattCharacteristic?,
    val pmdData: BluetoothGattCharacteristic?,
    val batteryLevel: BluetoothGattCharacteristic?
)

data class DescriptorWrite(
    val characteristic: BluetoothGattCharacteristic,
    val descriptor: BluetoothGattDescriptor,
    val value: ByteArray
)

/**
 * Thin helper for host apps that already own Android BLE scanning, connection,
 * runtime permissions, and GATT operation queuing.
 */
class PolarH10AndroidBridge {
    fun findCharacteristics(gatt: BluetoothGatt): PolarH10Characteristics {
        val heartRate = gatt.getService(PolarH10Gatt.HeartRateService)
            ?.getCharacteristic(PolarH10Gatt.HeartRateMeasurement)
        val pmd = gatt.getService(PolarH10Gatt.PmdService)
        val battery = gatt.getService(PolarH10Gatt.BatteryService)
            ?.getCharacteristic(PolarH10Gatt.BatteryLevel)
        return PolarH10Characteristics(
            heartRateMeasurement = heartRate,
            pmdControlPoint = pmd?.getCharacteristic(PolarH10Gatt.PmdControlPoint),
            pmdData = pmd?.getCharacteristic(PolarH10Gatt.PmdData),
            batteryLevel = battery
        )
    }

    fun subscriptionWrites(chars: PolarH10Characteristics): List<DescriptorWrite> {
        val writes = mutableListOf<DescriptorWrite>()
        chars.heartRateMeasurement?.let {
            writes += descriptorWrite(it, BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE)
        }
        chars.pmdControlPoint?.let {
            writes += descriptorWrite(it, BluetoothGattDescriptor.ENABLE_INDICATION_VALUE)
        }
        chars.pmdData?.let {
            writes += descriptorWrite(it, BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE)
        }
        return writes
    }

    @SuppressLint("MissingPermission")
    fun writeDescriptor(gatt: BluetoothGatt, write: DescriptorWrite): Boolean {
        gatt.setCharacteristicNotification(write.characteristic, true)
        write.descriptor.value = write.value
        return gatt.writeDescriptor(write.descriptor)
    }

    @SuppressLint("MissingPermission")
    fun writeGetSettings(gatt: BluetoothGatt, controlPoint: BluetoothGattCharacteristic, kind: PmdStreamKind): Boolean =
        writeControlPoint(gatt, controlPoint, PolarH10Protocol.buildGetSettingsRequest(kind))

    @SuppressLint("MissingPermission")
    fun writeStartEcg(gatt: BluetoothGatt, controlPoint: BluetoothGattCharacteristic): Boolean =
        writeControlPoint(gatt, controlPoint, PolarH10Protocol.buildStartEcgRequest())

    @SuppressLint("MissingPermission")
    fun writeStartAcc(gatt: BluetoothGatt, controlPoint: BluetoothGattCharacteristic): Boolean =
        writeControlPoint(gatt, controlPoint, PolarH10Protocol.buildStartAccRequest())

    @SuppressLint("MissingPermission")
    fun writeStop(gatt: BluetoothGatt, controlPoint: BluetoothGattCharacteristic, kind: PmdStreamKind): Boolean =
        writeControlPoint(gatt, controlPoint, PolarH10Protocol.buildStopRequest(kind))

    fun decodeCharacteristicEvent(
        characteristic: BluetoothGattCharacteristic,
        value: ByteArray
    ): PolarH10SignalEvent? {
        return when (characteristic.uuid) {
            PolarH10Gatt.HeartRateMeasurement ->
                PolarH10Protocol.decodeHeartRateMeasurement(value)?.let { PolarH10SignalEvent.HeartRateRr(it) }
            PolarH10Gatt.PmdControlPoint ->
                PolarH10Protocol.parseControlResponse(value)?.let { PolarH10SignalEvent.Control(it) }
            PolarH10Gatt.PmdData ->
                PolarH10Protocol.decodePmdDataFrame(value)
            else -> null
        }
    }

    private fun descriptorWrite(
        characteristic: BluetoothGattCharacteristic,
        value: ByteArray
    ): DescriptorWrite {
        val descriptor = characteristic.getDescriptor(PolarH10Gatt.CccdDescriptor)
            ?: error("Characteristic ${characteristic.uuid} has no CCCD descriptor.")
        return DescriptorWrite(characteristic, descriptor, value)
    }

    @SuppressLint("MissingPermission")
    private fun writeControlPoint(
        gatt: BluetoothGatt,
        controlPoint: BluetoothGattCharacteristic,
        command: ByteArray
    ): Boolean {
        controlPoint.value = command
        return gatt.writeCharacteristic(controlPoint)
    }
}
