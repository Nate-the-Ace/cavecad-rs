// SPIKE (2026-12-23): the peer link on Android. A hub is a BluetoothGattServer with one service (a write
// characteristic for clients, a notify characteristic with its CCCD) and an LE advertiser; a client scans for the
// service, connects (LE transport, MTU 517 asked for), subscribes and scans again whenever the link drops. Clients
// write without response; Android still calls onCharacteristicWrite once a write is queued, which paces the next. None of it
// touches btleplug's objects, so the X1 keeps its link. Text is cut into chunks (first byte 1 on a message's last
// chunk, 0 before). Events queue here until the page polls. See ../../../../README.md for the field tests.
@file:Suppress("DEPRECATION", "MissingPermission")

package app.cavecad.peerlink

import android.Manifest
import android.app.Activity
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothGattServer
import android.bluetooth.BluetoothGattServerCallback
import android.bluetooth.BluetoothGattService
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.le.AdvertiseCallback
import android.bluetooth.le.AdvertiseData
import android.bluetooth.le.AdvertiseSettings
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanFilter
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.ParcelUuid
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.ByteArrayOutputStream
import java.util.UUID

private val SERVICE: UUID = UUID.fromString("7a1c0001-5e3b-4c8e-9f2a-ca7e00c0ffee")
private val WRITE: UUID = UUID.fromString("7a1c0002-5e3b-4c8e-9f2a-ca7e00c0ffee")
private val NOTIFY: UUID = UUID.fromString("7a1c0003-5e3b-4c8e-9f2a-ca7e00c0ffee")
private val CCCD: UUID = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")

@InvokeArg
class HubArgs {
  var name: String? = null
  var saver: Boolean = false
}

@InvokeArg
class JoinArgs {
  var saver: Boolean = false
}

@InvokeArg
class SendArgs {
  var link: String? = null
  lateinit var text: String
}

/** Cuts a message into chunks of at most `room` bytes: one flag byte (1 = last), then the bytes. */
fun chunks(text: String, room: Int): List<ByteArray> {
  val bytes = text.toByteArray(Charsets.UTF_8)
  val size = maxOf(1, room - 1)
  val out = ArrayList<ByteArray>()
  var at = 0
  do {
    val end = minOf(bytes.size, at + size)
    val c = ByteArray(1 + end - at)
    c[0] = if (end >= bytes.size) 1 else 0
    System.arraycopy(bytes, at, c, 1, end - at)
    out.add(c)
    at = end
  } while (at < bytes.size)
  return out
}

@TauriPlugin
class PeerLinkPlugin(private val activity: Activity) : Plugin(activity) {
  private val lock = Object()
  private val main = Handler(Looper.getMainLooper())
  private var events = ArrayList<JSObject>()
  private var state = "idle"
  private val partial = HashMap<String, ByteArrayOutputStream>()

  // hub
  private var server: BluetoothGattServer? = null
  private var notifyChar: BluetoothGattCharacteristic? = null
  private val subscribed = HashMap<String, BluetoothDevice>()
  private val mtu = HashMap<String, Int>()
  private val notifyQueue = ArrayDeque<Pair<BluetoothDevice, ByteArray>>()
  private var notifying = false
  private var advertising = false

  /** Spare the battery while apart: low-power advertising and scanning (found more slowly when phones meet). */
  private var saver = false

  // client
  private var joining = false
  private var scanning = false
  private var gatt: BluetoothGatt? = null
  private var writeChar: BluetoothGattCharacteristic? = null
  private var clientUp = false
  private var clientMtu = 23
  private val writeQueue = ArrayDeque<ByteArray>()
  private var writing = false

  private val manager: BluetoothManager
    get() = activity.getSystemService(Context.BLUETOOTH_SERVICE) as BluetoothManager

  // ---- events

  private fun emit(e: JSObject) {
    e.put("at", System.currentTimeMillis())
    synchronized(lock) {
      events.add(e)
      if (events.size > 5000) events = ArrayList(events.subList(events.size - 5000, events.size))
    }
  }

  private fun ev(kind: String, vararg kv: Pair<String, Any?>): JSObject {
    val o = JSObject()
    o.put("e", kind)
    for ((k, v) in kv) o.put(k, v)
    return o
  }

  private fun log(text: String) = emit(ev("log", "text" to text))

  private fun setState(s: String, detail: String = "") {
    synchronized(lock) { state = s }
    emit(ev("state", "state" to s, "detail" to detail))
  }

  private fun take(link: String, chunk: ByteArray) {
    if (chunk.isEmpty()) return
    val text: String?
    synchronized(lock) {
      val buf = partial.getOrPut(link) { ByteArrayOutputStream() }
      buf.write(chunk, 1, chunk.size - 1)
      if (chunk[0].toInt() == 1) {
        text = buf.toString("UTF-8")
        partial.remove(link)
      } else text = null
    }
    if (text != null) emit(ev("msg", "link" to link, "text" to text))
  }

  // ---- permissions

  private fun missing(): List<String> {
    val need = if (Build.VERSION.SDK_INT >= 31)
      listOf(Manifest.permission.BLUETOOTH_SCAN, Manifest.permission.BLUETOOTH_CONNECT, Manifest.permission.BLUETOOTH_ADVERTISE)
    else listOf(Manifest.permission.ACCESS_FINE_LOCATION)
    return need.filter { ContextCompat.checkSelfPermission(activity, it) != PackageManager.PERMISSION_GRANTED }
  }

  /** False (and the person asked) when a permission is missing: the page asks them to tap again once granted. */
  private fun ready(invoke: Invoke): Boolean {
    val m = missing()
    if (m.isNotEmpty()) {
      ActivityCompat.requestPermissions(activity, m.toTypedArray(), 7301)
      invoke.reject("Bluetooth permission asked for: allow it, then tap again")
      return false
    }
    if (manager.adapter?.isEnabled != true) {
      invoke.reject("Bluetooth is off")
      return false
    }
    return true
  }

  // ---- commands

  @Command
  fun startHub(invoke: Invoke) {
    val args = invoke.parseArgs(HubArgs::class.java)
    if (!ready(invoke)) return
    stopAll()
    saver = args.saver
    setState("starting", if (saver) "hub, saver" else "hub")
    val s = manager.openGattServer(activity, serverCallback)
    if (s == null) {
      invoke.reject("could not open a GATT server")
      setState("error", "openGattServer failed")
      return
    }
    server = s
    val service = BluetoothGattService(SERVICE, BluetoothGattService.SERVICE_TYPE_PRIMARY)
    val write = BluetoothGattCharacteristic(
      WRITE,
      BluetoothGattCharacteristic.PROPERTY_WRITE or BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE,
      BluetoothGattCharacteristic.PERMISSION_WRITE,
    )
    val notify = BluetoothGattCharacteristic(
      NOTIFY, BluetoothGattCharacteristic.PROPERTY_NOTIFY, BluetoothGattCharacteristic.PERMISSION_READ,
    )
    notify.addDescriptor(
      BluetoothGattDescriptor(CCCD, BluetoothGattDescriptor.PERMISSION_READ or BluetoothGattDescriptor.PERMISSION_WRITE),
    )
    service.addCharacteristic(write)
    service.addCharacteristic(notify)
    notifyChar = notify
    s.addService(service) // advertising starts in onServiceAdded
    log("hub opening as ${args.name ?: "CaveCAD"}")
    invoke.resolve(ev("ok", "ok" to true))
  }

  @Command
  fun join(invoke: Invoke) {
    val args = invoke.parseArgs(JoinArgs::class.java)
    if (!ready(invoke)) return
    stopAll()
    saver = args.saver
    synchronized(lock) { joining = true }
    setState("starting", "client")
    scan()
    invoke.resolve(ev("ok", "ok" to true))
  }

  @Command
  fun stop(invoke: Invoke) {
    stopAll()
    setState("idle")
    invoke.resolve(ev("ok", "ok" to true))
  }

  @Command
  fun send(invoke: Invoke) {
    val args = invoke.parseArgs(SendArgs::class.java)
    val link = args.link ?: ""
    var sent = 0
    if (server != null) {
      synchronized(lock) {
        val targets = subscribed.filterKeys { link.isEmpty() || it == link }.values
        for (d in targets) {
          val room = (mtu[d.address] ?: 23) - 3
          for (c in chunks(args.text, room)) notifyQueue.addLast(d to c)
          sent++
        }
      }
      pumpNotify()
    } else if (clientUp && (link.isEmpty() || link == gatt?.device?.address)) {
      synchronized(lock) { for (c in chunks(args.text, clientMtu - 3)) writeQueue.addLast(c) }
      sent = 1
      pumpWrite()
    }
    invoke.resolve(ev("ok", "links" to sent))
  }

  @Command
  fun readRssi(invoke: Invoke) {
    gatt?.readRemoteRssi()
    invoke.resolve(ev("ok", "ok" to true))
  }

  @Command
  fun poll(invoke: Invoke) {
    val out: List<JSObject>
    val st: String
    synchronized(lock) {
      out = events
      events = ArrayList()
      st = state
    }
    val arr = JSArray()
    for (e in out) arr.put(e)
    val o = JSObject()
    o.put("state", st)
    o.put("events", arr)
    invoke.resolve(o)
  }

  private fun stopAll() {
    synchronized(lock) { joining = false }
    main.removeCallbacksAndMessages(null)
    if (advertising) manager.adapter?.bluetoothLeAdvertiser?.stopAdvertising(advertiseCallback)
    advertising = false
    server?.close()
    server = null
    notifyChar = null
    if (scanning) manager.adapter?.bluetoothLeScanner?.stopScan(scanCallback)
    scanning = false
    gatt?.disconnect()
    gatt?.close()
    gatt = null
    synchronized(lock) {
      subscribed.clear()
      mtu.clear()
      notifyQueue.clear()
      notifying = false
      writeChar = null
      clientUp = false
      writeQueue.clear()
      writing = false
      partial.clear()
    }
  }

  // ---- hub

  private val advertiseCallback = object : AdvertiseCallback() {
    override fun onStartSuccess(settingsInEffect: AdvertiseSettings) {
      advertising = true
      setState("advertising", "hub")
    }

    override fun onStartFailure(errorCode: Int) {
      setState("error", "advertise failed ($errorCode)")
    }
  }

  private fun advertise() {
    val adv = manager.adapter?.bluetoothLeAdvertiser
    if (adv == null) {
      setState("error", "this phone cannot advertise")
      return
    }
    val settings = AdvertiseSettings.Builder()
      .setAdvertiseMode(if (saver) AdvertiseSettings.ADVERTISE_MODE_LOW_POWER else AdvertiseSettings.ADVERTISE_MODE_LOW_LATENCY)
      .setTxPowerLevel(AdvertiseSettings.ADVERTISE_TX_POWER_HIGH)
      .setConnectable(true)
      .build()
    // A 128-bit UUID fills most of the 31 bytes: no name.
    val data = AdvertiseData.Builder().addServiceUuid(ParcelUuid(SERVICE)).setIncludeDeviceName(false).build()
    adv.startAdvertising(settings, data, advertiseCallback)
  }

  private val serverCallback = object : BluetoothGattServerCallback() {
    override fun onServiceAdded(status: Int, service: BluetoothGattService) {
      if (status == BluetoothGatt.GATT_SUCCESS) advertise() else setState("error", "addService $status")
    }

    override fun onConnectionStateChange(device: BluetoothDevice, status: Int, newState: Int) {
      val id = device.address
      if (newState == BluetoothProfile.STATE_DISCONNECTED) {
        val was: Boolean
        val left: Int
        synchronized(lock) {
          was = subscribed.remove(id) != null
          mtu.remove(id)
          partial.remove(id)
          notifyQueue.removeAll { it.first.address == id }
          left = subscribed.size
        }
        if (was) emit(ev("down", "link" to id, "reason" to "disconnected ($status)"))
        setState(if (left == 0) "advertising" else "linked", "$left client(s)")
      } else if (newState == BluetoothProfile.STATE_CONNECTED) {
        log("client $id connected")
      }
    }

    override fun onMtuChanged(device: BluetoothDevice, m: Int) {
      synchronized(lock) { mtu[device.address] = m }
      log("client ${device.address} mtu $m")
    }

    override fun onDescriptorWriteRequest(
      device: BluetoothDevice, requestId: Int, descriptor: BluetoothGattDescriptor, preparedWrite: Boolean,
      responseNeeded: Boolean, offset: Int, value: ByteArray?,
    ) {
      if (responseNeeded) server?.sendResponse(device, requestId, BluetoothGatt.GATT_SUCCESS, 0, value)
      if (descriptor.uuid != CCCD) return
      val on = value != null && value.isNotEmpty() && value[0].toInt() != 0
      val id = device.address
      val n: Int
      synchronized(lock) {
        if (on) subscribed[id] = device else subscribed.remove(id)
        n = subscribed.size
      }
      if (on) emit(ev("up", "link" to id, "role" to "hub", "mtu" to (mtu[id] ?: 23)))
      else emit(ev("down", "link" to id, "reason" to "unsubscribed"))
      setState(if (n == 0) "advertising" else "linked", "$n client(s)")
    }

    override fun onCharacteristicWriteRequest(
      device: BluetoothDevice, requestId: Int, characteristic: BluetoothGattCharacteristic, preparedWrite: Boolean,
      responseNeeded: Boolean, offset: Int, value: ByteArray?,
    ) {
      if (responseNeeded) server?.sendResponse(device, requestId, BluetoothGatt.GATT_SUCCESS, 0, null)
      if (characteristic.uuid == WRITE && value != null) take(device.address, value)
    }

    override fun onNotificationSent(device: BluetoothDevice, status: Int) {
      synchronized(lock) { notifying = false }
      pumpNotify()
    }
  }

  private fun pumpNotify() {
    val s = server ?: return
    val ch = notifyChar ?: return
    val next: Pair<BluetoothDevice, ByteArray>
    synchronized(lock) {
      if (notifying) return
      next = notifyQueue.removeFirstOrNull() ?: return
      notifying = true
    }
    val ok = if (Build.VERSION.SDK_INT >= 33) {
      s.notifyCharacteristicChanged(next.first, ch, false, next.second) == BluetoothGatt.GATT_SUCCESS
    } else {
      ch.value = next.second
      s.notifyCharacteristicChanged(next.first, ch, false)
    }
    if (!ok) {
      // Busy: put it back and try again shortly.
      synchronized(lock) {
        notifyQueue.addFirst(next)
        notifying = false
      }
      main.postDelayed({ pumpNotify() }, 20)
    }
  }

  // ---- client

  private val scanCallback = object : ScanCallback() {
    override fun onScanResult(callbackType: Int, result: ScanResult) {
      if (gatt != null) return
      val d = result.device
      emit(ev("found", "link" to d.address, "rssi" to result.rssi))
      emit(ev("rssi", "link" to d.address, "rssi" to result.rssi))
      manager.adapter?.bluetoothLeScanner?.stopScan(this)
      scanning = false
      setState("connecting", d.address)
      gatt = d.connectGatt(activity, false, clientCallback, BluetoothDevice.TRANSPORT_LE)
    }

    override fun onScanFailed(errorCode: Int) {
      scanning = false
      log("scan failed ($errorCode)")
      rescanLater(5000)
    }
  }

  private fun scan() {
    if (!synchronized(lock) { joining } || scanning || gatt != null) return
    val sc = manager.adapter?.bluetoothLeScanner
    if (sc == null) {
      setState("off", "bluetooth not on")
      rescanLater(5000)
      return
    }
    val filter = ScanFilter.Builder().setServiceUuid(ParcelUuid(SERVICE)).build()
    val settings = ScanSettings.Builder()
      .setScanMode(if (saver) ScanSettings.SCAN_MODE_LOW_POWER else ScanSettings.SCAN_MODE_LOW_LATENCY)
      .build()
    sc.startScan(listOf(filter), settings, scanCallback)
    scanning = true
    setState("scanning")
  }

  /** Android refuses a sixth scan start in 30 s, so a lost link waits a little before looking again. */
  private fun rescanLater(ms: Long) {
    main.postDelayed({ scan() }, ms)
  }

  private val clientCallback = object : BluetoothGattCallback() {
    override fun onConnectionStateChange(g: BluetoothGatt, status: Int, newState: Int) {
      if (newState == BluetoothProfile.STATE_CONNECTED) {
        log("connected, asking for mtu")
        g.requestConnectionPriority(BluetoothGatt.CONNECTION_PRIORITY_HIGH)
        g.requestMtu(517)
      } else if (newState == BluetoothProfile.STATE_DISCONNECTED) {
        val id = g.device.address
        val was: Boolean
        synchronized(lock) {
          was = clientUp
          clientUp = false
          writeChar = null
          writeQueue.clear()
          writing = false
          partial.remove(id)
        }
        g.close()
        if (gatt === g) gatt = null
        if (was) emit(ev("down", "link" to id, "reason" to "disconnected ($status)")) else log("lost $id ($status)")
        rescanLater(2000)
      }
    }

    override fun onMtuChanged(g: BluetoothGatt, m: Int, status: Int) {
      synchronized(lock) { clientMtu = if (status == BluetoothGatt.GATT_SUCCESS) m else 23 }
      log("mtu $m")
      g.discoverServices()
    }

    override fun onServicesDiscovered(g: BluetoothGatt, status: Int) {
      val s = g.getService(SERVICE)
      val w = s?.getCharacteristic(WRITE)
      val n = s?.getCharacteristic(NOTIFY)
      if (w == null || n == null) {
        log("no peer service ($status)")
        g.disconnect()
        return
      }
      synchronized(lock) { writeChar = w }
      g.setCharacteristicNotification(n, true)
      val d = n.getDescriptor(CCCD)
      if (Build.VERSION.SDK_INT >= 33) {
        g.writeDescriptor(d, BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE)
      } else {
        d.value = BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
        g.writeDescriptor(d)
      }
    }

    override fun onDescriptorWrite(g: BluetoothGatt, d: BluetoothGattDescriptor, status: Int) {
      if (status != BluetoothGatt.GATT_SUCCESS) {
        log("subscribe failed ($status)")
        g.disconnect()
        return
      }
      synchronized(lock) { clientUp = true }
      emit(ev("up", "link" to g.device.address, "role" to "client", "mtu" to clientMtu - 3))
      setState("linked", g.device.address)
      g.readRemoteRssi()
      pumpWrite()
    }

    override fun onCharacteristicChanged(g: BluetoothGatt, c: BluetoothGattCharacteristic, value: ByteArray) {
      if (c.uuid == NOTIFY) take(g.device.address, value)
    }

    override fun onCharacteristicChanged(g: BluetoothGatt, c: BluetoothGattCharacteristic) {
      if (Build.VERSION.SDK_INT >= 33) return // the call above has it
      if (c.uuid == NOTIFY) take(g.device.address, c.value ?: return)
    }

    override fun onCharacteristicWrite(g: BluetoothGatt, c: BluetoothGattCharacteristic, status: Int) {
      if (status != BluetoothGatt.GATT_SUCCESS) log("write failed ($status)")
      synchronized(lock) { writing = false }
      pumpWrite()
    }

    override fun onReadRemoteRssi(g: BluetoothGatt, rssi: Int, status: Int) {
      if (status == BluetoothGatt.GATT_SUCCESS) emit(ev("rssi", "link" to g.device.address, "rssi" to rssi))
    }
  }

  private fun pumpWrite() {
    val g = gatt ?: return
    val next: ByteArray
    val ch: BluetoothGattCharacteristic
    synchronized(lock) {
      if (writing || !clientUp) return
      ch = writeChar ?: return
      next = writeQueue.removeFirstOrNull() ?: return
      writing = true
    }
    val ok = if (Build.VERSION.SDK_INT >= 33) {
      g.writeCharacteristic(ch, next, BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE) == BluetoothGatt.GATT_SUCCESS
    } else {
      ch.writeType = BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE
      ch.value = next
      g.writeCharacteristic(ch)
    }
    if (!ok) {
      synchronized(lock) {
        writeQueue.addFirst(next)
        writing = false
      }
      main.postDelayed({ pumpWrite() }, 20)
    }
  }
}
