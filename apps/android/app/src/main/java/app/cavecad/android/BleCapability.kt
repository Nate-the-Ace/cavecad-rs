package app.cavecad.android

import android.annotation.SuppressLint
import android.app.Activity
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothStatusCodes
import android.bluetooth.le.BluetoothLeScanner
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.location.LocationManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

/** Runtime permission seam: the activity owns the system dialog. */
interface BlePermissions {
    fun granted(): Boolean
    /** Asks the person; [done] is called on the main thread with whether everything needed was granted. */
    fun request(done: (Boolean) -> Unit)

    companion object {
        /** API 29-30: location (scanning); API 31+: the dedicated Bluetooth permissions. */
        fun needed(sdk: Int): Array<String> =
            if (sdk >= 31) arrayOf("android.permission.BLUETOOTH_SCAN", "android.permission.BLUETOOTH_CONNECT")
            else arrayOf("android.permission.ACCESS_FINE_LOCATION")
    }
}

/** Radio state words from `BluetoothAdapter.ACTION_STATE_CHANGED`. */
object BleRadio {
    /** Off, or on its way off: nothing can be scanned or kept connected any more. */
    fun isOff(state: Int) = state == BluetoothAdapter.STATE_OFF || state == BluetoothAdapter.STATE_TURNING_OFF
}

/**
 * The `ble` capability over android.bluetooth.le, as docs/NATIVE-BRIDGE.md describes. Passes bytes through and
 * never interprets them. Everything runs on the main thread: GATT callbacks arrive on binder threads and are
 * hopped over with [Bridge.mainPost] before touching any state or replying.
 */
@SuppressLint("MissingPermission")
class BleCapability(
    private val activity: Activity,
    private val permissions: BlePermissions,
) : BridgeCapability {
    override val namespace = "ble"

    private val handler = Handler(Looper.getMainLooper())
    private var bridge: Bridge? = null
    private val schedule: (Long, Runnable) -> (() -> Unit) = { ms, r ->
        handler.postDelayed(r, ms)
        val cancel: () -> Unit = { handler.removeCallbacks(r) }
        cancel
    }

    // pick
    private var scanner: BluetoothLeScanner? = null
    private var pickCall: Call? = null
    private var picker: BlePickerDialog? = null
    private var scanCallback: ScanCallback? = null
    private val found = HashMap<String, BluetoothDevice>()

    private val links = HashMap<String, Link>()

    /** The radio went off under us: fail a pending pick, and drop every link (pending ops fail, `disconnected` is emitted). */
    private fun onRadioOff() {
        val c = pickCall
        if (c != null) {
            pickCall = null
            stopScan(); picker?.dismissSilently(); picker = null
            c.fail("bluetooth-off")
        }
        links.values.toList().forEach { it.teardown(if (it.ready) "disconnected" else "bluetooth-off") }
    }

    private val radioReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action != BluetoothAdapter.ACTION_STATE_CHANGED) return
            val state = intent.getIntExtra(BluetoothAdapter.EXTRA_STATE, BluetoothAdapter.ERROR)
            if (BleRadio.isOff(state)) main { onRadioOff() }
        }
    }

    init {
        ContextCompat.registerReceiver(activity, radioReceiver, IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED), ContextCompat.RECEIVER_NOT_EXPORTED)
    }

    private fun main(r: () -> Unit) { (bridge?.mainPost ?: { x: Runnable -> handler.post(x) })(Runnable { r() }) }

    override fun handle(call: Call, bridge: Bridge) {
        this.bridge = bridge
        when (call.type) {
            "pick" -> pick(call)
            "connect" -> connect(call)
            "subscribe" -> subscribe(call)
            "read" -> read(call)
            "write" -> write(call)
            "disconnect" -> disconnect(call)
            else -> call.fail("unknown-message")
        }
    }

    /** The screen is going away: stop scanning and drop every link so no radio stays busy. */
    fun shutdown() {
        try { activity.unregisterReceiver(radioReceiver) } catch (_: Exception) {}
        endPick(null)
        links.values.toList().forEach { it.teardown("disconnected", emitDisconnected = false) }
    }

    // MARK: pick

    private fun pick(call: Call) {
        val adapter = (activity.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager)?.adapter
        if (adapter == null || !activity.packageManager.hasSystemFeature(PackageManager.FEATURE_BLUETOOTH_LE)) return call.fail("unsupported")
        if (permissions.granted()) proceed(adapter, call)
        else permissions.request { ok -> if (ok) proceed(adapter, call) else call.fail("permission") }
    }

    private fun proceed(adapter: BluetoothAdapter, call: Call) {
        if (!adapter.isEnabled) return call.fail("bluetooth-off")
        if (Build.VERSION.SDK_INT < 31) {
            val lm = activity.getSystemService(Context.LOCATION_SERVICE) as LocationManager
            if (!lm.isLocationEnabled) return call.fail("location-off")
        }
        val sc = adapter.bluetoothLeScanner ?: return call.fail("bluetooth-off")
        endPick(null) // a second pick replaces the first
        val prefixes = strings(call.data.optJSONArray("namePrefixes"))
        val services = strings(call.data.optJSONArray("filterServices"))
        val any = call.data.optBoolean("anyDevice", false)
        pickCall = call
        found.clear()
        val dlg = BlePickerDialog(activity) { address -> endPick(address) }
        picker = dlg
        val cb = object : ScanCallback() {
            override fun onScanResult(callbackType: Int, r: ScanResult) {
                val rec = r.scanRecord
                val name = rec?.deviceName ?: r.device.name ?: ""
                val advertised = rec?.serviceUuids?.map { it.uuid.toString() } ?: emptyList()
                if (!BleMatch.matches(name, advertised, prefixes, services, any)) return
                found[r.device.address] = r.device
                dlg.update(r.device.address, name, r.rssi)
            }

            override fun onScanFailed(errorCode: Int) {
                val c = pickCall; pickCall = null
                stopScan(); picker?.dismissSilently(); picker = null
                c?.fail("unsupported")
            }
        }
        scanner = sc; scanCallback = cb
        dlg.show()
        try {
            sc.startScan(null, ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).build(), cb)
        } catch (e: Exception) {
            val c = pickCall; pickCall = null
            picker?.dismissSilently(); picker = null; scanCallback = null
            c?.fail("permission")
        }
    }

    private fun stopScan() {
        try { scanCallback?.let { scanner?.stopScan(it) } } catch (_: Exception) {}
        scanCallback = null
    }

    /** The dialog was resolved (or a new pick replaces it): stop scanning and answer the pending call. */
    private fun endPick(address: String?) {
        stopScan()
        picker?.dismissSilently(); picker = null
        val call = pickCall ?: return
        pickCall = null
        val dev = address?.let { found[it] } ?: return call.succeed(JSONObject.NULL)
        call.succeed(mapOf("deviceId" to dev.address, "name" to (dev.name ?: "")))
    }

    private fun strings(a: JSONArray?): List<String> = (0 until (a?.length() ?: 0)).map { a!!.optString(it) }

    // MARK: connect and discover

    private fun connect(call: Call) {
        val id = call.data.optString("deviceId")
        val dev = found[id] ?: return call.fail("no-device")
        links[id]?.teardown("connect-failed", emitDisconnected = false) // a repeated connect replaces the first
        val link = Link(dev)
        links[id] = link
        link.connectCall = call
        link.connectTimeout = schedule(20_000, Runnable { link.teardown("connect-failed") })
        val g = dev.connectGatt(activity, false, link, BluetoothDevice.TRANSPORT_LE)
        if (g == null) link.teardown("connect-failed") else link.gatt = g
    }

    private fun disconnect(call: Call) {
        links[call.data.optString("deviceId")]?.requestDisconnect()
        call.succeed()
    }

    private fun propsOf(c: BluetoothGattCharacteristic): List<String> {
        val p = c.properties
        val out = ArrayList<String>()
        if (p and BluetoothGattCharacteristic.PROPERTY_READ != 0) out.add("read")
        if (p and BluetoothGattCharacteristic.PROPERTY_WRITE != 0) out.add("write")
        if (p and BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE != 0) out.add("writeNoResponse")
        if (p and BluetoothGattCharacteristic.PROPERTY_NOTIFY != 0) out.add("notify")
        if (p and BluetoothGattCharacteristic.PROPERTY_INDICATE != 0) out.add("indicate")
        return out
    }

    private fun charKey(c: BluetoothGattCharacteristic) =
        BleUuid.normalize(c.service.uuid.toString()) + "/" + BleUuid.normalize(c.uuid.toString())

    // MARK: characteristics

    private fun withChar(call: Call, body: (Link, BluetoothGattCharacteristic) -> Unit) {
        val link = links[call.data.optString("deviceId")]
        val g = link?.gatt
        if (link == null || g == null || !link.ready) return call.fail("no-device")
        val c = try {
            g.getService(UUID.fromString(BleUuid.normalize(call.data.optString("service"))))
                ?.getCharacteristic(UUID.fromString(BleUuid.normalize(call.data.optString("char"))))
        } catch (e: IllegalArgumentException) { null }
        if (c == null) return call.fail("no-characteristic")
        body(link, c)
    }

    private fun subscribe(call: Call) = withChar(call) { link, c ->
        val props = c.properties
        val mode = when {
            props and BluetoothGattCharacteristic.PROPERTY_NOTIFY != 0 -> BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
            props and BluetoothGattCharacteristic.PROPERTY_INDICATE != 0 -> BluetoothGattDescriptor.ENABLE_INDICATION_VALUE
            else -> return@withChar call.fail("subscribe-failed")
        }
        val cccd = c.getDescriptor(CCCD) ?: return@withChar call.fail("subscribe-failed")
        link.queue.enqueue(BleSerialQueue.Op("sub:" + charKey(c), start = {
            link.gatt!!.setCharacteristicNotification(c, true) && link.writeDescriptor(cccd, mode)
        }, onResult = { r -> if (r.ok) call.succeed() else call.fail("subscribe-failed") }))
    }

    private fun read(call: Call) = withChar(call) { link, c ->
        link.queue.enqueue(BleSerialQueue.Op("read:" + charKey(c), start = { link.gatt!!.readCharacteristic(c) }, onResult = { r ->
            if (r.ok) call.succeed(mapOf("hex" to BleUuid.hex(r.payload as? ByteArray ?: ByteArray(0)))) else call.fail("read-failed")
        }))
    }

    private fun write(call: Call) = withChar(call) { link, c ->
        val data = BleUuid.bytes(call.data.optString("hex"))
        // Without response only if the characteristic can; otherwise fall back to with response.
        val noResponse = !call.data.optBoolean("response", false) &&
            c.properties and BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE != 0
        val type = if (noResponse) BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE else BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT
        // Without response the op completes as soon as the stack accepts the write (no callback is awaited).
        link.queue.enqueue(BleSerialQueue.Op("write:" + charKey(c), start = { link.writeChar(c, data, type) }, onResult = { r ->
            if (r.ok) call.succeed() else call.fail("write-failed")
        }, completesOnStart = noResponse))
    }

    // MARK: one connection

    private inner class Link(val device: BluetoothDevice) : BluetoothGattCallback() {
        var gatt: BluetoothGatt? = null
        val queue = BleSerialQueue(schedule)
        var connectCall: Call? = null
        var connectTimeout: (() -> Unit)? = null
        var ready = false
        private var closed = false

        private fun current() = links[device.address] === this && !closed

        fun requestDisconnect() {
            gatt?.disconnect()
            // Normally onConnectionStateChange follows; if the stack never reports it, clean up anyway.
            schedule(2000, Runnable { teardown("disconnected") })
        }

        /** Fails everything waiting on this device, closes the gatt, tells the page. Idempotent. */
        fun teardown(word: String, emitDisconnected: Boolean = true) {
            if (closed) return
            closed = true
            connectTimeout?.invoke(); connectTimeout = null
            queue.clear(word)
            connectCall?.fail(word); connectCall = null
            try { gatt?.close() } catch (_: Exception) {}
            if (links[device.address] === this) links.remove(device.address)
            if (emitDisconnected) bridge?.emit("ble", "disconnected", mapOf("deviceId" to device.address))
        }

        @Suppress("DEPRECATION")
        fun writeChar(c: BluetoothGattCharacteristic, data: ByteArray, type: Int): Boolean {
            val g = gatt ?: return false
            return if (Build.VERSION.SDK_INT >= 33) g.writeCharacteristic(c, data, type) == BluetoothStatusCodes.SUCCESS
            else { c.writeType = type; c.value = data; g.writeCharacteristic(c) }
        }

        @Suppress("DEPRECATION")
        fun writeDescriptor(d: BluetoothGattDescriptor, value: ByteArray): Boolean {
            val g = gatt ?: return false
            return if (Build.VERSION.SDK_INT >= 33) g.writeDescriptor(d, value) == BluetoothStatusCodes.SUCCESS
            else { d.value = value; g.writeDescriptor(d) }
        }

        private fun onConnected() {
            // X1 packets are 64 bytes: negotiate the MTU before discovery.
            queue.enqueue(BleSerialQueue.Op("mtu", start = { gatt!!.requestMtu(247) }, onResult = { }))
            queue.enqueue(BleSerialQueue.Op("discover", start = { gatt!!.discoverServices() }, onResult = { r ->
                if (!r.ok) { teardown("connect-failed"); gatt?.disconnect(); return@Op }
                ready = true
                connectTimeout?.invoke(); connectTimeout = null
                val tree = (gatt?.services ?: emptyList()).map { s ->
                    mapOf("uuid" to BleUuid.normalize(s.uuid.toString()),
                        "chars" to s.characteristics.map { mapOf("uuid" to BleUuid.normalize(it.uuid.toString()), "props" to propsOf(it)) })
                }
                connectCall?.succeed(mapOf("deviceId" to device.address, "services" to tree)); connectCall = null
            }))
        }

        override fun onConnectionStateChange(g: BluetoothGatt, status: Int, newState: Int) = main {
            if (!current()) return@main
            if (newState == android.bluetooth.BluetoothProfile.STATE_CONNECTED && status == BluetoothGatt.GATT_SUCCESS) onConnected()
            else if (newState == android.bluetooth.BluetoothProfile.STATE_DISCONNECTED || status != BluetoothGatt.GATT_SUCCESS)
                teardown(if (ready) "disconnected" else "connect-failed")
        }

        override fun onMtuChanged(g: BluetoothGatt, mtu: Int, status: Int) = main { if (current()) queue.finish("mtu") }

        override fun onServicesDiscovered(g: BluetoothGatt, status: Int) = main {
            if (current()) queue.finish("discover", error = if (status == BluetoothGatt.GATT_SUCCESS) null else "failed")
        }

        override fun onDescriptorWrite(g: BluetoothGatt, d: BluetoothGattDescriptor, status: Int) {
            val key = "sub:" + charKey(d.characteristic)
            main { if (current()) queue.finish(key, error = if (status == BluetoothGatt.GATT_SUCCESS) null else "failed") }
        }

        override fun onCharacteristicWrite(g: BluetoothGatt, c: BluetoothGattCharacteristic, status: Int) {
            val key = "write:" + charKey(c)
            main { if (current()) queue.finish(key, error = if (status == BluetoothGatt.GATT_SUCCESS) null else "failed") }
        }

        // API 33+ delivers the value as a parameter; older releases only call the deprecated overload.
        override fun onCharacteristicRead(g: BluetoothGatt, c: BluetoothGattCharacteristic, value: ByteArray, status: Int) =
            read(c, value.copyOf(), status)

        @Deprecated("API 33 uses the overload with value")
        @Suppress("DEPRECATION")
        override fun onCharacteristicRead(g: BluetoothGatt, c: BluetoothGattCharacteristic, status: Int) {
            if (Build.VERSION.SDK_INT < 33) read(c, c.value?.copyOf() ?: ByteArray(0), status)
        }

        private fun read(c: BluetoothGattCharacteristic, value: ByteArray, status: Int) {
            val key = "read:" + charKey(c)
            main { if (current()) queue.finish(key, payload = value, error = if (status == BluetoothGatt.GATT_SUCCESS) null else "failed") }
        }

        override fun onCharacteristicChanged(g: BluetoothGatt, c: BluetoothGattCharacteristic, value: ByteArray) =
            changed(c, value.copyOf())

        @Deprecated("API 33 uses the overload with value")
        @Suppress("DEPRECATION")
        override fun onCharacteristicChanged(g: BluetoothGatt, c: BluetoothGattCharacteristic) {
            if (Build.VERSION.SDK_INT < 33) changed(c, c.value?.copyOf() ?: ByteArray(0))
        }

        private fun changed(c: BluetoothGattCharacteristic, value: ByteArray) {
            val s = BleUuid.normalize(c.service.uuid.toString()); val ch = BleUuid.normalize(c.uuid.toString())
            main {
                if (current()) bridge?.emit("ble", "value", mapOf("deviceId" to device.address, "service" to s, "char" to ch, "hex" to BleUuid.hex(value)))
            }
        }
    }

    companion object {
        val CCCD: UUID = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")
    }
}
