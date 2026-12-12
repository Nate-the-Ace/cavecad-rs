// The Tauri side of CaveCAD's Android clip recorder. `record` opens ClipRecordActivity (CameraX: 720p, sound, 30 s, the
// direction samples on the recording's own clock). When CameraX cannot open the camera it falls back to the phone's
// camera app (ACTION_VIDEO_CAPTURE: high quality, 30 s, 100 MB), sampling the rotation vector here; that track is
// anchored at the clip's end (when the camera app hands it back).
package app.cavecad.clipcamera

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.media.MediaMetadataRetriever
import android.os.SystemClock
import android.provider.MediaStore
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import org.json.JSONObject

@TauriPlugin
class ClipCameraPlugin(private val activity: Activity) : Plugin(activity), SensorEventListener {
    private val sensors = activity.getSystemService(Context.SENSOR_SERVICE) as SensorManager
    private val fallbackSamples = ArrayList<Double>()
    private var lastAt = 0.0

    /** Flattened [at, heading (NaN: none), tilt] samples as the page expects them: [[at, heading|null, tilt], …]. */
    private fun samplesOf(flat: DoubleArray): JSArray {
        val out = JSArray()
        var i = 0
        while (i + 2 < flat.size) {
            val s = JSArray()
            s.put(flat[i])
            if (flat[i + 1].isNaN()) s.put(JSONObject.NULL) else s.put(flat[i + 1])
            s.put(flat[i + 2])
            out.put(s)
            i += 3
        }
        return out
    }

    @Command
    fun record(invoke: Invoke) {
        startActivityForResult(invoke, Intent(activity, ClipRecordActivity::class.java), "recorded")
    }

    @ActivityCallback
    fun recorded(invoke: Invoke, result: ActivityResult) {
        val data = result.data
        when (result.resultCode) {
            Activity.RESULT_OK -> {
                val out = JSObject()
                out.put("path", data?.getStringExtra("path"))
                out.put("seconds", data?.getDoubleExtra("seconds", 0.0))
                out.put("ended", data?.getDoubleExtra("ended", 0.0))
                out.put("samples", samplesOf(data?.getDoubleArrayExtra("samples") ?: DoubleArray(0)))
                invoke.resolve(out)
            }
            Activity.RESULT_FIRST_USER -> fallback(invoke) // CameraX could not open the camera
            else -> invoke.resolve(JSObject().apply { put("path", JSONObject.NULL) }) // cancelled
        }
    }

    /** The phone's camera app: no 720p setting, but the 30 s and 100 MB limits hold. */
    private fun fallback(invoke: Invoke) {
        val intent = Intent(MediaStore.ACTION_VIDEO_CAPTURE).apply {
            putExtra(MediaStore.EXTRA_DURATION_LIMIT, 30)
            putExtra(MediaStore.EXTRA_SIZE_LIMIT, 100L * 1024 * 1024)
            putExtra(MediaStore.EXTRA_VIDEO_QUALITY, 1)
        }
        fallbackSamples.clear()
        lastAt = 0.0
        sensors.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR)?.let { sensors.registerListener(this, it, SensorManager.SENSOR_DELAY_GAME) }
        startActivityForResult(invoke, intent, "recordedByCameraApp")
    }

    @ActivityCallback
    fun recordedByCameraApp(invoke: Invoke, result: ActivityResult) {
        val ended = SystemClock.elapsedRealtimeNanos() / 1e9 // when the camera app handed the clip back
        sensors.unregisterListener(this)
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) {
            invoke.resolve(JSObject().apply { put("path", JSONObject.NULL) })
            return
        }
        val type = activity.contentResolver.getType(uri) ?: "video/mp4"
        val ext = if (type.contains("quicktime")) "mov" else "mp4"
        val file = File(activity.cacheDir, "cavecad-clip-${System.currentTimeMillis()}.$ext")
        activity.contentResolver.openInputStream(uri)?.use { input -> file.outputStream().use { input.copyTo(it) } }
        val meta = MediaMetadataRetriever()
        meta.setDataSource(file.absolutePath)
        val ms = meta.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toDoubleOrNull()
        meta.release()
        val out = JSObject()
        out.put("path", file.absolutePath)
        out.put("seconds", if (ms == null) JSONObject.NULL else ms / 1000.0)
        out.put("samples", samplesOf(fallbackSamples.toDoubleArray()))
        out.put("ended", ended)
        invoke.resolve(out)
    }

    override fun onSensorChanged(e: SensorEvent) {
        val at = e.timestamp / 1e9
        if (at - lastAt < 0.09) return
        lastAt = at
        val r = FloatArray(9)
        SensorManager.getRotationMatrixFromVector(r, e.values)
        val tilt = Math.toDegrees(Math.asin((-r[8].toDouble()).coerceIn(-1.0, 1.0)))
        val heading = if (Math.abs(tilt) > 80) Double.NaN else (Math.toDegrees(Math.atan2(-r[2].toDouble(), -r[5].toDouble())) + 360) % 360
        fallbackSamples.add(at); fallbackSamples.add(heading); fallbackSamples.add(tilt)
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) {}
}
