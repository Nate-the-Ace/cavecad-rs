// CaveCAD on Android: records a station clip in the app with CameraX: the back camera at 720p (Quality.HD, or the
// nearest the phone has), with sound, stopping itself at 30 s or 100 MB. While it records, the rotation-vector sensor
// (magnetic north) is sampled 10 times a second. The back camera looks along the device's -Z; in the world frame
// (x east, y north, z up) that is minus the third column of R. Samples and the recording's start share one clock
// (elapsedRealtimeNanos), so the track lines up with the clip exactly. When CameraX cannot open the camera, the
// activity answers RESULT_FIRST_USER and the plugin falls back to the phone's camera app.
package app.cavecad.clipcamera

import android.Manifest
import android.annotation.SuppressLint
import android.content.Intent
import android.content.pm.PackageManager
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.Bundle
import android.os.SystemClock
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.camera.core.CameraSelector
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.video.FallbackStrategy
import androidx.camera.video.FileOutputOptions
import androidx.camera.video.Quality
import androidx.camera.video.QualitySelector
import androidx.camera.video.Recorder
import androidx.camera.video.Recording
import androidx.camera.video.VideoCapture
import androidx.camera.video.VideoRecordEvent
import androidx.camera.view.PreviewView
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import java.io.File

class ClipRecordActivity : AppCompatActivity(), SensorEventListener {
    private lateinit var preview: PreviewView
    private lateinit var button: Button
    private lateinit var timer: TextView
    private lateinit var sensors: SensorManager
    private var capture: VideoCapture<Recorder>? = null
    private var recording: Recording? = null
    private var file: File? = null
    private var startAt = Double.NaN
    private var lastAt = 0.0
    private val samples = ArrayList<Double>() // at, heading (NaN: none), tilt; flattened

    private fun now() = SystemClock.elapsedRealtimeNanos() / 1e9

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        sensors = getSystemService(SENSOR_SERVICE) as SensorManager
        preview = PreviewView(this)
        timer = TextView(this).apply { textSize = 18f; setTextColor(0xFFFFFFFF.toInt()); text = "0:00 / 0:30" }
        button = Button(this).apply { text = "Record"; isEnabled = false; setOnClickListener { toggle() } }
        val root = FrameLayout(this)
        root.addView(preview, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        root.addView(timer, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply { topMargin = 48 })
        root.addView(button, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = 64 })
        setContentView(root)
        val need = arrayOf(Manifest.permission.CAMERA, Manifest.permission.RECORD_AUDIO)
        if (need.all { ContextCompat.checkSelfPermission(this, it) == PackageManager.PERMISSION_GRANTED }) open()
        else ActivityCompat.requestPermissions(this, need, 1)
    }

    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, permissions, results)
        if (results.isNotEmpty() && results.all { it == PackageManager.PERMISSION_GRANTED }) open()
        else { setResult(RESULT_CANCELED); finish() } // no permission: nothing recorded (the person said no)
    }

    private fun open() {
        val future = ProcessCameraProvider.getInstance(this)
        future.addListener({
            try {
                val provider = future.get()
                val recorder = Recorder.Builder()
                    .setQualitySelector(QualitySelector.from(Quality.HD, FallbackStrategy.lowerQualityOrHigherThan(Quality.HD)))
                    .build()
                val video = VideoCapture.withOutput(recorder)
                val shown = Preview.Builder().build().also { it.setSurfaceProvider(preview.surfaceProvider) }
                provider.unbindAll()
                provider.bindToLifecycle(this, CameraSelector.DEFAULT_BACK_CAMERA, shown, video)
                capture = video
                button.isEnabled = true
            } catch (e: Exception) {
                setResult(RESULT_FIRST_USER, Intent().putExtra("error", e.message ?: "camera")) // the plugin falls back
                finish()
            }
        }, ContextCompat.getMainExecutor(this))
    }

    private fun toggle() {
        val r = recording
        if (r != null) r.stop() else start()
    }

    @SuppressLint("MissingPermission") // asked for in onCreate
    private fun start() {
        val video = capture ?: return
        val out = File(cacheDir, "cavecad-clip-${System.currentTimeMillis()}.mp4")
        file = out
        val options = FileOutputOptions.Builder(out).setDurationLimitMillis(30_000).setFileSizeLimit(100L * 1024 * 1024).build()
        samples.clear()
        lastAt = 0.0
        sensors.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR)?.let { sensors.registerListener(this, it, SensorManager.SENSOR_DELAY_GAME) }
        recording = video.output.prepareRecording(this, options).withAudioEnabled().start(ContextCompat.getMainExecutor(this)) { e ->
            when (e) {
                is VideoRecordEvent.Start -> {
                    startAt = now()
                    button.text = "Stop"
                }
                is VideoRecordEvent.Status -> {
                    val s = (e.recordingStats.recordedDurationNanos / 1_000_000_000L).toInt()
                    timer.text = "0:%02d / 0:30".format(s)
                }
                is VideoRecordEvent.Finalize -> done(e)
                else -> {}
            }
        }
    }

    private fun done(e: VideoRecordEvent.Finalize) {
        sensors.unregisterListener(this)
        recording = null
        val stopped = !e.hasError() ||
            e.error == VideoRecordEvent.Finalize.ERROR_DURATION_LIMIT_REACHED ||
            e.error == VideoRecordEvent.Finalize.ERROR_FILE_SIZE_LIMIT_REACHED
        val out = file
        if (!stopped || out == null || startAt.isNaN()) {
            setResult(RESULT_FIRST_USER, Intent().putExtra("error", "recording failed (${e.error})"))
            finish()
            return
        }
        val seconds = e.recordingStats.recordedDurationNanos / 1e9
        setResult(
            RESULT_OK,
            Intent()
                .putExtra("path", out.absolutePath)
                .putExtra("seconds", seconds)
                .putExtra("ended", startAt + seconds) // the clip's end on the samples' clock: they line up exactly
                .putExtra("samples", samples.toDoubleArray()),
        )
        finish()
    }

    override fun onSensorChanged(e: SensorEvent) {
        val at = e.timestamp / 1e9 // elapsedRealtimeNanos, the clock startAt uses
        if (at - lastAt < 0.09) return
        lastAt = at
        val r = FloatArray(9)
        SensorManager.getRotationMatrixFromVector(r, e.values)
        val east = -r[2].toDouble()
        val north = -r[5].toDouble()
        val up = -r[8].toDouble()
        val tilt = Math.toDegrees(Math.asin(up.coerceIn(-1.0, 1.0)))
        val heading = if (Math.abs(tilt) > 80) Double.NaN else (Math.toDegrees(Math.atan2(east, north)) + 360) % 360
        samples.add(at); samples.add(heading); samples.add(tilt)
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) {}

    override fun onDestroy() {
        sensors.unregisterListener(this)
        recording?.stop()
        super.onDestroy()
    }
}
