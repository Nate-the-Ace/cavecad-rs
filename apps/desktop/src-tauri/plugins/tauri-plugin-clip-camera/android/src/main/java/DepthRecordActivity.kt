// CaveCAD on Android with ARCore depth: records a station clip with ARCore's estimated depth. ARCore's Shared Camera
// opens the back camera through Camera2; its surfaces and a MediaRecorder's surface (1280x720 H.264, AAC, at most 30 s
// and 100 MB) share one capture session. ARCore draws the camera into a GL texture, which this activity also shows as
// the viewfinder, and gives a 16-bit millimetre depth image each frame; about 10 a second are kept, deflated, and written
// as a `.depth` file (crates/cave-depth format 1, source "estimated") with the camera's intrinsics scaled to the depth
// image and the clip's SHA-256. Heading and tilt come from the rotation vector, as in ClipRecordActivity. When ARCore or
// its depth is missing the activity answers RESULT_FIRST_USER and the plugin opens the CameraX recorder instead.
//
// The clip keeps the sensor's pixels and is marked turned for showing (MediaRecorder's orientation hint, from the
// sensor's orientation and how the phone is held when the recorder opens; the screen is then locked so the two agree);
// the depth header says the same turn (`video_rotation`). ARCore's camera image is 4:3 while the clip is 16:9: the
// clip is the centre of the same picture, which is how crates/cave-depth maps clip pixels onto depth pixels (checked
// by hand in the cave test, Task 13). The clip's start on the samples' clock (elapsedRealtime) is taken just after
// MediaRecorder.start() returns, so the track may lead the clip by a frame or so. Depth frames and card times count
// from the first ARCore frame after the recorder starts, on ARCore's own camera clock (not always elapsedRealtime).
package app.cavecad.clipcamera

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.media.MediaRecorder
import android.opengl.GLES11Ext
import android.opengl.GLES20
import android.opengl.GLSurfaceView
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.view.Gravity
import android.view.Surface
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import com.google.ar.core.ArCoreApk
import com.google.ar.core.Config
import com.google.ar.core.Coordinates2d
import com.google.ar.core.Session
import com.google.ar.core.SharedCamera
import com.google.ar.core.exceptions.NotYetAvailableException
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import java.security.MessageDigest
import java.util.EnumSet
import java.util.zip.Deflater
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10

class DepthRecordActivity : AppCompatActivity(), GLSurfaceView.Renderer, SensorEventListener {
    private lateinit var gl: GLSurfaceView
    private lateinit var button: Button
    private lateinit var timer: TextView
    private lateinit var sensors: SensorManager
    private var session: Session? = null
    private var shared: SharedCamera? = null
    private var cameraId = ""
    private var device: CameraDevice? = null
    private var capture: CameraCaptureSession? = null
    private var recorder: MediaRecorder? = null
    private val thread = HandlerThread("cavecad-depth").apply { start() }
    private val handler = Handler(thread.looper)
    private var texture = 0
    private var program = 0
    private var ready = false
    @Volatile private var recording = false
    private var startAt = Double.NaN // the clip's start on the samples' clock (elapsedRealtime): `ended` only
    /** Time zero for depth frames and card times: the first ARCore frame after the recorder starts. ARCore's camera
     *  clock need not be elapsedRealtime, so the two clocks are never mixed. */
    @Volatile private var arZero = Double.NaN
    private var lastDepth = -1.0
    private val frames = ArrayList<Triple<Double, FloatArray, ByteArray>>() // t, pose (3x4 row-major), deflated mm
    private var depthW = 0
    private var depthH = 0
    private var lens: DoubleArray? = null // fx, fy, cx, cy in depth pixels
    private val samples = ArrayList<Double>()
    private var lastSample = 0.0
    private lateinit var file: File
    /** How the clip is turned for showing, clockwise degrees (MediaRecorder's orientation hint). */
    private var rotation = 0

    private fun now() = SystemClock.elapsedRealtimeNanos() / 1e9
    private fun giveUp(why: String) {
        setResult(RESULT_FIRST_USER, Intent().putExtra("error", why))
        finish()
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        sensors = getSystemService(SENSOR_SERVICE) as SensorManager
        gl = GLSurfaceView(this).apply {
            preserveEGLContextOnPause = true
            setEGLContextClientVersion(2)
            setRenderer(this@DepthRecordActivity)
            renderMode = GLSurfaceView.RENDERMODE_CONTINUOUSLY
        }
        timer = TextView(this).apply { textSize = 18f; setTextColor(0xFFFFFFFF.toInt()); text = "0:00 / 0:30" }
        button = Button(this).apply { text = "Record"; isEnabled = false; setOnClickListener { toggle() } }
        val root = FrameLayout(this)
        root.addView(gl, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        root.addView(timer, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply { topMargin = 48 })
        root.addView(button, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = 64 })
        overlay = CardFinder.Overlay(this)
        root.addView(overlay, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        setContentView(root)
        // Back while recording stops and keeps the clip, as Stop does; before recording it cancels
        onBackPressedDispatcher.addCallback(this, object : androidx.activity.OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (recording) stop() else { setResult(RESULT_CANCELED); finish() }
            }
        })
        intent.getStringExtra("current")?.let { labels[CardFinder.CURRENT] = it }
        intent.getStringExtra("forward")?.let { labels[CardFinder.FORWARD] = it }
        intent.getStringExtra("rear")?.let { labels[CardFinder.REAR] = it }
        checkArCore(0)
    }

    /** ARCore may still be checking (UNKNOWN_CHECKING) on the first ask: look again every 200 ms for up to 2 s
     *  before falling back to the plain recorder. */
    private fun checkArCore(tries: Int) {
        if (isFinishing || isDestroyed) return
        when (val a = ArCoreApk.getInstance().checkAvailability(this)) {
            ArCoreApk.Availability.SUPPORTED_INSTALLED -> askAndOpen()
            else -> if (a.isTransient && tries < 10) button.postDelayed({ checkArCore(tries + 1) }, 200) else giveUp("no ARCore")
        }
    }

    private fun askAndOpen() {
        val need = arrayOf(Manifest.permission.CAMERA, Manifest.permission.RECORD_AUDIO)
        if (need.all { granted(it) }) open()
        else ActivityCompat.requestPermissions(this, need, 1)
    }

    private fun granted(p: String) = ContextCompat.checkSelfPermission(this, p) == PackageManager.PERMISSION_GRANTED

    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, permissions, results)
        // the camera is needed; without the microphone the clip records silently (as ClipRecordActivity does)
        if (granted(Manifest.permission.CAMERA)) open()
        else { setResult(RESULT_CANCELED); finish() }
    }

    private fun open() {
        try {
            val s = Session(this, EnumSet.of(Session.Feature.SHARED_CAMERA))
            if (!s.isDepthModeSupported(Config.DepthMode.AUTOMATIC)) { s.close(); return giveUp("no ARCore depth") }
            s.configure(s.config.apply { depthMode = Config.DepthMode.AUTOMATIC; focusMode = Config.FocusMode.AUTO })
            session = s
            showGeometry()
            shared = s.sharedCamera
            cameraId = s.cameraConfig.cameraId
            file = File(cacheDir, "cavecad-clip-${System.currentTimeMillis()}.mp4")
            val manager = getSystemService(Context.CAMERA_SERVICE) as CameraManager
            val sensor = manager.getCameraCharacteristics(cameraId).get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 90
            @Suppress("DEPRECATION")
            val held = when (windowManager.defaultDisplay.rotation) {
                Surface.ROTATION_90 -> 90
                Surface.ROTATION_180 -> 180
                Surface.ROTATION_270 -> 270
                else -> 0
            }
            rotation = (sensor - held + 360) % 360 // the back camera's turn for showing
            requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_LOCKED // the hint stays right while it records
            val sound = granted(Manifest.permission.RECORD_AUDIO)
            @Suppress("DEPRECATION")
            val r = (if (Build.VERSION.SDK_INT >= 31) MediaRecorder(this) else MediaRecorder()).apply {
                if (sound) setAudioSource(MediaRecorder.AudioSource.MIC)
                setVideoSource(MediaRecorder.VideoSource.SURFACE)
                setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
                setOutputFile(file.absolutePath)
                setVideoEncodingBitRate(6_000_000)
                setVideoFrameRate(30)
                setVideoSize(1280, 720)
                setVideoEncoder(MediaRecorder.VideoEncoder.H264)
                if (sound) setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
                setMaxDuration(30_000)
                setMaxFileSize(100L * 1024 * 1024)
                setOrientationHint(rotation)
                setOnInfoListener { _, what, _ ->
                    if (what == MediaRecorder.MEDIA_RECORDER_INFO_MAX_DURATION_REACHED || what == MediaRecorder.MEDIA_RECORDER_INFO_MAX_FILESIZE_REACHED) runOnUiThread { stop() }
                }
                prepare()
            }
            recorder = r
            shared!!.setAppSurfaces(cameraId, listOf(r.surface))
            val onDevice = object : CameraDevice.StateCallback() {
                override fun onOpened(d: CameraDevice) {
                    device = d
                    val surfaces = shared!!.arCoreSurfaces + r.surface
                    val req = d.createCaptureRequest(CameraDevice.TEMPLATE_RECORD).apply { surfaces.forEach { addTarget(it) } }
                    val onSession = object : CameraCaptureSession.StateCallback() {
                        override fun onConfigured(cs: CameraCaptureSession) {
                            capture = cs
                            cs.setRepeatingRequest(req.build(), null, handler)
                            s.resume()
                            ready = true
                            runOnUiThread { button.isEnabled = true }
                        }
                        override fun onConfigureFailed(cs: CameraCaptureSession) = runOnUiThread { giveUp("camera session") }
                    }
                    @Suppress("DEPRECATION")
                    d.createCaptureSession(surfaces, shared!!.createARSessionStateCallback(onSession, handler), handler)
                }
                override fun onDisconnected(d: CameraDevice) { d.close() }
                override fun onError(d: CameraDevice, error: Int) = runOnUiThread { giveUp("camera error $error") }
            }
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
                manager.openCamera(cameraId, shared!!.createARDeviceStateCallback(onDevice, handler), handler)
            }
        } catch (e: Exception) {
            giveUp(e.message ?: "ARCore")
        }
    }

    private fun toggle() = if (recording) stop() else start()

    private fun start() {
        val r = recorder ?: return
        samples.clear()
        frames.clear()
        lastDepth = -1.0
        sensors.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR)?.let { sensors.registerListener(this, it, SensorManager.SENSOR_DELAY_GAME) }
        arZero = Double.NaN
        r.start()
        startAt = now()
        recording = true
        button.text = "Stop"
        val began = SystemClock.elapsedRealtime()
        fun tick() {
            if (!recording) return
            val sec = ((SystemClock.elapsedRealtime() - began) / 1000).toInt()
            timer.text = "0:%02d / 0:30".format(minOf(sec, 30))
            timer.postDelayed({ tick() }, 250)
        }
        tick()
    }

    private fun stop() {
        if (!recording) return
        recording = false
        ready = false
        sensors.unregisterListener(this)
        try { recorder?.stop() } catch (_: RuntimeException) { /* too short: nothing written */ }
        // GLSurfaceView.onPause returns once the GL thread has left onDrawFrame, so session.update() is never running
        // while the session pauses (and lens, depth size and frames are no longer being written)
        gl.onPause()
        session?.pause()
        capture?.close()
        device?.close()
        val seconds = clipSeconds(file)
        if (seconds == null) {
            // stopped within about a second: MediaRecorder wrote no playable file, so there is no clip to give
            file.delete()
            setResult(RESULT_CANCELED)
            finish()
            return
        }
        val depth = writeDepth()
        setResult(
            RESULT_OK,
            Intent()
                .putExtra("path", file.absolutePath)
                .putExtra("seconds", seconds)
                .putExtra("ended", startAt + seconds)
                .putExtra("samples", samples.toDoubleArray())
                .putExtra("depth_path", depth?.absolutePath),
        )
        finish()
    }

    // ---- GL: the viewfinder from ARCore's camera texture, and depth while recording ----
    override fun onSurfaceCreated(unused: GL10?, config: EGLConfig?) {
        val t = IntArray(1)
        GLES20.glGenTextures(1, t, 0)
        texture = t[0]
        GLES20.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, texture)
        GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_MIN_FILTER, GLES20.GL_LINEAR)
        GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_MAG_FILTER, GLES20.GL_LINEAR)
        program = link(
            "attribute vec2 p; attribute vec2 uv; varying vec2 v; void main() { v = uv; gl_Position = vec4(p, 0.0, 1.0); }",
            "#extension GL_OES_EGL_image_external : require\nprecision mediump float; varying vec2 v; uniform samplerExternalOES t; void main() { gl_FragColor = texture2D(t, v); }",
        )
    }

    override fun onSurfaceChanged(unused: GL10?, w: Int, h: Int) {
        GLES20.glViewport(0, 0, w, h)
        viewW = w
        viewH = h
        showGeometry()
    }

    @Volatile private var viewW = 0
    @Volatile private var viewH = 0

    /** Tells ARCore the view's size and turn; also called when the session opens after the permission prompt, when
     *  the surface may already have been sized with no session to tell. */
    private fun showGeometry() {
        if (viewW == 0 || viewH == 0) return
        @Suppress("DEPRECATION")
        session?.setDisplayGeometry(windowManager.defaultDisplay.rotation, viewW, viewH)
    }

    private val quad: FloatBuffer = floats(floatArrayOf(-1f, -1f, 1f, -1f, -1f, 1f, 1f, 1f))
    private val uvs: FloatBuffer = floats(FloatArray(8))

    override fun onDrawFrame(unused: GL10?) {
        GLES20.glClear(GLES20.GL_COLOR_BUFFER_BIT)
        val s = session ?: return
        if (!ready) return
        s.setCameraTextureName(texture)
        val frame = try { s.update() } catch (_: Exception) { return }
        frame.transformCoordinates2d(Coordinates2d.OPENGL_NORMALIZED_DEVICE_COORDINATES, quad.apply { rewind() }, Coordinates2d.TEXTURE_NORMALIZED, uvs.apply { rewind() })
        GLES20.glUseProgram(program)
        val p = GLES20.glGetAttribLocation(program, "p")
        val uv = GLES20.glGetAttribLocation(program, "uv")
        GLES20.glVertexAttribPointer(p, 2, GLES20.GL_FLOAT, false, 0, quad.apply { rewind() })
        GLES20.glVertexAttribPointer(uv, 2, GLES20.GL_FLOAT, false, 0, uvs.apply { rewind() })
        GLES20.glEnableVertexAttribArray(p)
        GLES20.glEnableVertexAttribArray(uv)
        GLES20.glDrawArrays(GLES20.GL_TRIANGLE_STRIP, 0, 4)
        if (recording && arZero.isNaN()) arZero = frame.timestamp / 1e9
        findCards(frame)
        if (!recording) return
        val t = frame.timestamp / 1e9 - arZero // never negative: time zero is this clock's first frame
        if (t - lastDepth < 0.1) return
        try {
            frame.acquireDepthImage16Bits().use { img ->
                val plane = img.planes[0]
                val w = img.width
                val h = img.height
                val buf = plane.buffer.order(ByteOrder.LITTLE_ENDIAN)
                val raw = ByteBuffer.allocate(w * h * 2).order(ByteOrder.LITTLE_ENDIAN)
                for (y in 0 until h) for (x in 0 until w) raw.putShort(buf.getShort(y * plane.rowStride + x * plane.pixelStride))
                if (lens == null) {
                    val k = frame.camera.imageIntrinsics
                    val dims = k.imageDimensions
                    val sx = w.toDouble() / dims[0]
                    val sy = h.toDouble() / dims[1]
                    lens = doubleArrayOf(k.focalLength[0] * sx, k.focalLength[1] * sy, k.principalPoint[0] * sx, k.principalPoint[1] * sy)
                    depthW = w
                    depthH = h
                }
                val m = FloatArray(16)
                frame.camera.pose.toMatrix(m, 0) // column-major 4x4, camera to world
                val packed = Triple(t, floatArrayOf(m[0], m[4], m[8], m[12], m[1], m[5], m[9], m[13], m[2], m[6], m[10], m[14]), deflate(raw.array()))
                synchronized(frames) { if (recording) frames.add(packed) }
                if (startCamera == null) startCamera = doubleArrayOf(m[12].toDouble(), m[13].toDouble(), m[14].toDouble())
                lastDepth = t
            }
        } catch (_: NotYetAvailableException) { /* ARCore has no depth for this frame yet */ }
    }

    // ---- the station cards: AprilTag in ARCore's camera image, placed by the printed size and ARCore's pose ----
    private val cards = CardFinder.Tracker()
    private var startCamera: DoubleArray? = null
    private var lastCards = -1.0
    private lateinit var overlay: CardFinder.Overlay
    private val labels = HashMap<Int, String>()

    private fun findCards(frame: com.google.ar.core.Frame) {
        val now = frame.timestamp / 1e9
        if (now - lastCards < 0.2) return
        lastCards = now
        val t = if (recording && !arZero.isNaN()) now - arZero else -1.0
        try {
            frame.acquireCameraImage().use { img ->
                val y = img.planes[0]
                val w = img.width
                val h = img.height
                val grey = ByteArray(w * h)
                for (r in 0 until h) { y.buffer.position(r * y.rowStride); y.buffer.get(grey, r * w, w) }
                val k = frame.camera.imageIntrinsics
                val found = CardFinder.find(grey, w, h, k.focalLength, k.principalPoint, frame.camera.pose)
                if (recording && t >= 0) synchronized(cards) { found.forEach { cards.add(it, t) } }
                // corners on the screen now: the frame is only good until the next update
                val shown = found.map { s -> FloatArray(8).also { frame.transformCoordinates2d(Coordinates2d.IMAGE_PIXELS, s.corners, Coordinates2d.VIEW, it) } }
                val accepted = synchronized(cards) { cards.accepted.keys.toSet() }
                runOnUiThread { overlay.show(found, shown, accepted, labels) }
            }
        } catch (_: NotYetAvailableException) { /* no camera image this frame */ }
    }

    private fun writeDepth(): File? {
        val l = lens ?: return null
        val kept = synchronized(frames) { ArrayList(frames) }
        if (kept.isEmpty() || !file.exists()) return null
        val sha = MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") { "%02x".format(it) }
        val sc = startCamera ?: doubleArrayOf(0.0, 0.0, 0.0)
        val header = """{"version":1,"source":"estimated","width":$depthW,"height":$depthH,"video_width":1280,"video_height":720,"lens":{"fx":${l[0]},"fy":${l[1]},"cx":${l[2]},"cy":${l[3]}},"clip_sha":"$sha","north_aligned":false,"start_camera":[${sc[0]},${sc[1]},${sc[2]}],"cards":${synchronized(cards) { cards.cardsJson() }},"card_times":${synchronized(cards) { cards.timesJson() }},"posed":true,"video_rotation":$rotation}""".toByteArray()
        val out = ByteArrayOutputStream()
        fun u32(v: Int) = out.write(ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(v).array())
        fun f64(v: Double) = out.write(ByteBuffer.allocate(8).order(ByteOrder.LITTLE_ENDIAN).putDouble(v).array())
        out.write("CCDEPTH1".toByteArray())
        u32(header.size)
        out.write(header)
        u32(kept.size)
        fun f32(v: Float) = out.write(ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putFloat(v).array())
        for ((t, pose, z) in kept) { f64(t); pose.forEach { f32(it) }; u32(z.size); out.write(z) }
        val depth = File(cacheDir, file.name.replace(".mp4", ".depth"))
        depth.writeBytes(out.toByteArray())
        return depth
    }

    /** The clip's length in seconds, or null when the file is missing, empty or unreadable. */
    private fun clipSeconds(f: File): Double? {
        if (!f.exists() || f.length() == 0L) return null
        val meta = android.media.MediaMetadataRetriever()
        return try {
            meta.setDataSource(f.absolutePath)
            meta.extractMetadata(android.media.MediaMetadataRetriever.METADATA_KEY_DURATION)?.toDoubleOrNull()
                ?.let { it / 1000.0 }?.takeIf { it > 0 && it.isFinite() }
        } catch (_: RuntimeException) {
            null
        } finally {
            try { meta.release() } catch (_: Exception) {}
        }
    }

    private fun deflate(raw: ByteArray): ByteArray {
        val d = Deflater(6, true) // raw DEFLATE, as crates/cave-depth reads it
        d.setInput(raw)
        d.finish()
        val out = ByteArrayOutputStream()
        val chunk = ByteArray(64 * 1024)
        while (!d.finished()) out.write(chunk, 0, d.deflate(chunk))
        d.end()
        return out.toByteArray()
    }

    override fun onSensorChanged(e: SensorEvent) {
        val at = e.timestamp / 1e9
        if (at - lastSample < 0.09) return
        lastSample = at
        val r = FloatArray(9)
        SensorManager.getRotationMatrixFromVector(r, e.values)
        val tilt = Math.toDegrees(Math.asin((-r[8].toDouble()).coerceIn(-1.0, 1.0)))
        val heading = if (Math.abs(tilt) > 80) Double.NaN else (Math.toDegrees(Math.atan2(-r[2].toDouble(), -r[5].toDouble())) + 360) % 360
        samples.add(at); samples.add(heading); samples.add(tilt)
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) {}

    override fun onResume() { super.onResume(); gl.onResume() }
    override fun onPause() { gl.onPause(); super.onPause() }
    override fun onDestroy() {
        sensors.unregisterListener(this)
        if (recording) try { recorder?.stop() } catch (_: RuntimeException) {}
        recorder?.release()
        capture?.close()
        device?.close()
        session?.close()
        thread.quitSafely()
        super.onDestroy()
    }

    private companion object {
        fun floats(a: FloatArray): FloatBuffer = ByteBuffer.allocateDirect(a.size * 4).order(ByteOrder.nativeOrder()).asFloatBuffer().apply { put(a); rewind() }
        fun link(vs: String, fs: String): Int {
            fun shader(type: Int, src: String) = GLES20.glCreateShader(type).also { GLES20.glShaderSource(it, src); GLES20.glCompileShader(it) }
            return GLES20.glCreateProgram().also {
                GLES20.glAttachShader(it, shader(GLES20.GL_VERTEX_SHADER, vs))
                GLES20.glAttachShader(it, shader(GLES20.GL_FRAGMENT_SHADER, fs))
                GLES20.glLinkProgram(it)
            }
        }
    }
}
