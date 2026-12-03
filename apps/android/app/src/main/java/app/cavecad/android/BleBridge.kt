package app.cavecad.android

import android.Manifest
import android.app.Activity
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanResult
import android.content.Context
import android.content.pm.PackageManager
import android.location.LocationManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.webkit.JavascriptInterface
import android.webkit.WebView
import org.json.JSONArray
import org.json.JSONObject
import java.util.ArrayDeque
import java.util.UUID

/**
 * Bluetooth LE for the page. The web view has no Web Bluetooth, so the page's stand-in for `navigator.bluetooth`
 * (apps/web/src/lib/native-bluetooth.ts) calls `window.__caveNativeInvoke(cmd, args)`, which lands in [invoke] here.
 * The commands are the ones the desktop app answers (apps/desktop/src-tauri/src/ble.rs): ble_scan, ble_connect,
 * ble_disconnect, ble_read, ble_write, ble_subscribe, debug_log. Answers go back through `window.__caveNativeDone`;
 * notifications and dropped connections through `window.__cavecadBle` as `{"t":"notify",...}` / `{"t":"gone",...}`.
 */
class BleBridge(private val activity: Activity, private val web: WebView) {
    private val main = Handler(Looper.getMainLooper())
    private val adapter: BluetoothAdapter? = (activity.getSystemService(Context.BLUETOOTH_SERVICE) as BluetoothManager).adapter
    private val links = HashMap<String, Link>()
    private var scanning = false

    /** Permissions to ask for at start, by Android version. */
    fun neededPermissions(): Array<String> =
        if (Build.VERSION.SDK_INT >= 31) arrayOf(Manifest.permission.BLUETOOTH_SCAN, Manifest.permission.BLUETOOTH_CONNECT)
        else arrayOf(Manifest.permission.ACCESS_FINE_LOCATION)

    private fun missingPermission() = neededPermissions().any { activity.checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED }

    /** The page's door. Runs on a web view thread; the work is moved to the main thread. */
    @JavascriptInterface
    fun invoke(id: Int, cmd: String, args: String) {
        main.post {
            try {
                dispatch(id, cmd, JSONObject(args))
            } catch (e: Exception) {
                fail(id, e.message ?: e.toString())
            }
        }
    }

    fun close() {
        for (l in links.values) l.gatt?.close()
        links.clear()
    }

    private fun dispatch(id: Int, cmd: String, a: JSONObject) {
        when (cmd) {
            "debug_log" -> {
                val lines = a.optJSONArray("lines")
                if (lines != null) for (i in 0 until lines.length()) Log.d(TAG, lines.getString(i))
                done(id, "null")
            }
            "ble_scan" -> scan(id, a.optLong("ms", 3000).coerceIn(500, 15000))
            "ble_connect" -> link(id, a)?.connect(id)
            "ble_disconnect" -> {
                links.remove(a.getString("id"))?.let { it.userClosed = true; it.gatt?.disconnect() }
                done(id, "null")
            }
            "ble_read" -> link(id, a)?.queue(id, "read") { g -> find(g, a)?.let { g.readCharacteristic(it) } ?: false }
            "ble_write" -> link(id, a)?.queue(id, "write") { g ->
                val c = find(g, a) ?: return@queue false
                val bytes = a.getJSONArray("bytes")
                c.value = ByteArray(bytes.length()) { bytes.getInt(it).toByte() }
                c.writeType = if (a.optBoolean("withResponse", true)) BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT else BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE
                g.writeCharacteristic(c)
            }
            "ble_subscribe" -> link(id, a)?.queue(id, "subscribe") { g ->
                val c = find(g, a) ?: return@queue false
                g.setCharacteristicNotification(c, true)
                val d = c.getDescriptor(CCCD) ?: return@queue false
                val indicateOnly = c.properties and BluetoothGattCharacteristic.PROPERTY_NOTIFY == 0 && c.properties and BluetoothGattCharacteristic.PROPERTY_INDICATE != 0
                d.value = if (indicateOnly) BluetoothGattDescriptor.ENABLE_INDICATION_VALUE else BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
                g.writeDescriptor(d)
            }
            else -> fail(id, "Unknown command $cmd")
        }
    }

    /** The link for a device in the call's args, made on first use; null (with the call failed) when Bluetooth can't be used. */
    private fun link(id: Int, a: JSONObject): Link? {
        if (!usable(id)) return null
        val address = a.getString("id")
        return links.getOrPut(address) { Link(address) }
    }

    private fun usable(id: Int): Boolean {
        if (adapter == null || !adapter.isEnabled) return fail(id, "Bluetooth is turned off.").let { false }
        if (missingPermission()) return fail(id, "CaveCAD does not have Bluetooth permission. Allow it in the phone's app settings.").let { false }
        return true
    }

    private fun find(g: BluetoothGatt, a: JSONObject): BluetoothGattCharacteristic? {
        val uuid = a.getString("uuid")
        val service = a.optString("service", "")
        for (s in g.services) {
            if (service.isNotEmpty() && !s.uuid.toString().equals(service, true)) continue
            for (c in s.characteristics) if (c.uuid.toString().equals(uuid, true)) return c
        }
        return null
    }

    // ---- scanning ----

    private fun scan(id: Int, ms: Long) {
        if (!usable(id)) return
        if (Build.VERSION.SDK_INT <= 30) {
            val lm = activity.getSystemService(Context.LOCATION_SERVICE) as LocationManager
            if (!lm.isLocationEnabled) return fail(id, "Turn on Location in the phone's settings: Android needs it to find Bluetooth devices.")
        }
        val scanner = adapter!!.bluetoothLeScanner ?: return fail(id, "Bluetooth is turned off.")
        if (scanning) return fail(id, "Already looking for devices.")
        scanning = true
        val found = LinkedHashMap<String, JSONObject>()
        val cb = object : ScanCallback() {
            override fun onScanResult(callbackType: Int, r: ScanResult) {
                val rec = r.scanRecord
                val services = JSONArray()
                rec?.serviceUuids?.forEach { services.put(it.uuid.toString()) }
                found[r.device.address] = JSONObject()
                    .put("id", r.device.address)
                    .put("name", rec?.deviceName ?: r.device.name ?: JSONObject.NULL)
                    .put("services", services)
                    .put("rssi", r.rssi)
            }

            override fun onScanFailed(errorCode: Int) {
                scanning = false
                fail(id, "Could not look for devices (error $errorCode).")
            }
        }
        scanner.startScan(cb)
        main.postDelayed({
            if (!scanning) return@postDelayed // it failed to start, and said so
            scanner.stopScan(cb)
            scanning = false
            val sorted = found.values.sortedByDescending { it.optInt("rssi", Int.MIN_VALUE) }
            done(id, JSONArray(sorted).toString())
        }, ms)
    }

    // ---- one connected (or connecting) device ----

    private class Op(val callId: Int, val kind: String, val start: (BluetoothGatt) -> Boolean)

    private inner class Link(val address: String) {
        var gatt: BluetoothGatt? = null
        var ready = false
        /** The page asked for this disconnect, so it is not reported back as a drop. */
        var userClosed = false
        private var connectCall = -1
        private val pending = ArrayDeque<Op>()
        private var current: Op? = null

        fun connect(id: Int) {
            gatt?.close()
            ready = false
            userClosed = false
            connectCall = id
            gatt = adapter!!.getRemoteDevice(address).connectGatt(activity, false, callback, BluetoothDevice.TRANSPORT_LE)
        }

        /** Queues a GATT operation (Android allows one at a time); `start` begins it and says whether it could. */
        fun queue(id: Int, kind: String, start: (BluetoothGatt) -> Boolean) {
            if (!ready || gatt == null) return fail(id, "That device is not connected.")
            pending.add(Op(id, kind, start))
            next()
        }

        private fun next() {
            if (current != null) return
            val g = gatt ?: return
            val op = pending.poll() ?: return
            current = op
            val started = try { op.start(g) } catch (e: Exception) { false }
            if (!started) return finish(op, -1, null)
            // a stuck operation costs one try, not every one after it
            main.postDelayed({ if (current === op) finish(op, -2, null) }, OP_TIMEOUT_MS)
        }

        private fun finish(op: Op, status: Int, value: ByteArray?) {
            if (current !== op) return
            current = null
            if (status == BluetoothGatt.GATT_SUCCESS) {
                done(op.callId, if (op.kind == "read" && value != null) JSONArray(value.map { it.toInt() and 0xff }).toString() else "null")
            } else {
                fail(op.callId, "Could not ${op.kind} (status $status).")
            }
            next()
        }

        private fun dropped(reason: String) {
            val wasReady = ready
            ready = false
            gatt?.close()
            gatt = null
            current?.let { op -> current = null; fail(op.callId, reason) }
            while (true) fail((pending.poll() ?: break).callId, reason)
            if (connectCall >= 0) {
                fail(connectCall, reason)
                connectCall = -1
            } else if (wasReady && !userClosed) {
                tell(JSONObject().put("t", "gone").put("id", address))
            }
        }

        val callback = object : BluetoothGattCallback() {
            override fun onConnectionStateChange(g: BluetoothGatt, status: Int, newState: Int) {
                main.post {
                    if (g !== gatt) return@post
                    if (newState == BluetoothProfile.STATE_CONNECTED) g.discoverServices()
                    else if (newState == BluetoothProfile.STATE_DISCONNECTED) dropped("Could not connect: the instrument did not answer (status $status). Is it on and close by?")
                }
            }

            override fun onServicesDiscovered(g: BluetoothGatt, status: Int) {
                main.post {
                    if (g !== gatt || connectCall < 0) return@post
                    val id = connectCall
                    connectCall = -1
                    if (status != BluetoothGatt.GATT_SUCCESS) return@post fail(id, "Could not read the instrument's services (status $status).")
                    ready = true
                    val list = JSONArray()
                    for (s in g.services) {
                        val chars = JSONArray()
                        for (c in s.characteristics) chars.put(JSONObject().put("uuid", c.uuid.toString()).put("props", props(c.properties)))
                        list.put(JSONObject().put("uuid", s.uuid.toString()).put("chars", chars))
                    }
                    done(id, list.toString())
                }
            }

            override fun onCharacteristicRead(g: BluetoothGatt, c: BluetoothGattCharacteristic, status: Int) {
                val v = c.value
                main.post { current?.let { finish(it, status, v) } }
            }

            override fun onCharacteristicWrite(g: BluetoothGatt, c: BluetoothGattCharacteristic, status: Int) {
                main.post { current?.let { finish(it, status, null) } }
            }

            override fun onDescriptorWrite(g: BluetoothGatt, d: BluetoothGattDescriptor, status: Int) {
                main.post { current?.let { finish(it, status, null) } }
            }

            override fun onCharacteristicChanged(g: BluetoothGatt, c: BluetoothGattCharacteristic) {
                val v = c.value ?: return
                tell(
                    JSONObject().put("t", "notify").put("id", address).put("char", c.uuid.toString())
                        .put("bytes", JSONArray(v.map { it.toInt() and 0xff })),
                )
            }
        }
    }

    private fun props(flags: Int): JSONArray {
        val p = JSONArray()
        if (flags and BluetoothGattCharacteristic.PROPERTY_READ != 0) p.put("read")
        if (flags and BluetoothGattCharacteristic.PROPERTY_WRITE != 0) p.put("write")
        if (flags and BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE != 0) p.put("writeWithoutResponse")
        if (flags and BluetoothGattCharacteristic.PROPERTY_NOTIFY != 0) p.put("notify")
        if (flags and BluetoothGattCharacteristic.PROPERTY_INDICATE != 0) p.put("indicate")
        return p
    }

    // ---- answers to the page ----

    private fun done(id: Int, json: String) = js("window.__caveNativeDone($id,true,$json)")

    private fun fail(id: Int, message: String) = js("window.__caveNativeDone($id,false,${JSONObject.quote(message)})")

    private fun tell(msg: JSONObject) = js("window.__cavecadBle&&window.__cavecadBle($msg)")

    private fun js(script: String) {
        main.post { web.evaluateJavascript(script, null) }
    }

    companion object {
        private const val TAG = "CaveBle"
        private const val OP_TIMEOUT_MS = 10_000L
        private val CCCD: UUID = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")

        /** Defines `window.__caveNativeInvoke` (a Promise per call) over the `CaveNative` object. Runs before the page's own script. */
        const val SHIM = "(function(){var n=0,p={};" +
            "window.__caveNativeInvoke=function(cmd,args){return new Promise(function(res,rej){var id=++n;p[id]={res:res,rej:rej};" +
            "CaveNative.invoke(id,cmd,JSON.stringify(args||{}));});};" +
            "window.__caveNativeDone=function(id,ok,payload){var q=p[id];delete p[id];if(!q)return;if(ok)q.res(payload);else q.rej(new Error(payload));};})();"
    }
}
