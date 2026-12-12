// The Tauri side of CaveCAD's Android clip recorder. `record` opens ClipRecordActivity (CameraX: 720p, sound, 30 s, the
// direction samples on the recording's own clock). When CameraX cannot open the camera it falls back to the phone's
// camera app (ACTION_VIDEO_CAPTURE: high quality, 30 s, 100 MB). That clip has no direction track: the camera app
// does not say when it started or stopped recording (it hands the clip back only after its own review screen), so a
// track sampled here could not be lined up with the clip, and a shifted track is worse than none.
package app.cavecad.clipcamera

import android.app.Activity
import android.content.Intent
import android.media.MediaMetadataRetriever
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
class ClipCameraPlugin(private val activity: Activity) : Plugin(activity) {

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
        startActivityForResult(invoke, intent, "recordedByCameraApp")
    }

    @ActivityCallback
    fun recordedByCameraApp(invoke: Invoke, result: ActivityResult) {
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
        out.put("samples", JSArray()) // no track: its timing would be unknown (see the top of this file)
        out.put("ended", JSONObject.NULL)
        invoke.resolve(out)
    }
}
