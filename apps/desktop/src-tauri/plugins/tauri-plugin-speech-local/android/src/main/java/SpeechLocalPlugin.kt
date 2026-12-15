// On-device speech to text for CaveCAD's voice notes (Android 13 and later). The app writes a note's sound as bare
// 16-bit mono samples in its cache; the on-device recognizer (createOnDeviceSpeechRecognizer) reads that file through
// EXTRA_AUDIO_SOURCE in a segmented session, so a long note is read to its end and the sound never leaves the phone.
// Older Android cannot feed a recognizer a file (the web view already holds the microphone), so there `available` is
// false and the app shows nothing about a transcript.
package app.cavecad.speech

import android.app.Activity
import android.content.Intent
import android.media.AudioFormat
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.ParcelFileDescriptor
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.RecognitionSupport
import android.speech.RecognitionSupportCallback
import org.json.JSONArray
import android.speech.SpeechRecognizer
import androidx.annotation.RequiresApi
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

@InvokeArg
class TranscribeArgs {
  lateinit var path: String
  var rate: Int = 16000
  var raw: Boolean = true
  /** BCP-47 (`fr-FR`); null or empty for the device's own language. */
  var lang: String? = null
}

@TauriPlugin
class SpeechLocalPlugin(private val activity: Activity) : Plugin(activity) {
  @Volatile private var partial = ""
  private var recognizer: SpeechRecognizer? = null

  private fun text(t: String?): JSObject {
    val o = JSObject()
    if (t != null) o.put("text", t)
    return o
  }

  @Command
  fun available(invoke: Invoke) {
    val o = JSObject()
    o.put("available", Build.VERSION.SDK_INT >= 33 && SpeechRecognizer.isOnDeviceRecognitionAvailable(activity))
    invoke.resolve(o)
  }

  @Command
  fun progress(invoke: Invoke) {
    invoke.resolve(text(partial))
  }

  @Command
  fun languages(invoke: Invoke) {
    if (Build.VERSION.SDK_INT < 33 || !SpeechRecognizer.isOnDeviceRecognitionAvailable(activity)) {
      invoke.resolve(langs(emptyList()))
      return
    }
    activity.runOnUiThread { listLanguages(invoke) }
  }

  private fun langs(list: List<String>): JSObject {
    val o = JSObject()
    o.put("languages", JSONArray(list.distinct().sorted()))
    return o
  }

  @RequiresApi(33)
  private fun listLanguages(invoke: Invoke) {
    val r = SpeechRecognizer.createOnDeviceSpeechRecognizer(activity)
    val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
      putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
    }
    r.checkRecognitionSupport(intent, activity.mainExecutor, object : RecognitionSupportCallback {
      override fun onSupportResult(support: RecognitionSupport) {
        r.destroy()
        invoke.resolve(langs(support.installedOnDeviceLanguages))
      }
      override fun onError(error: Int) {
        r.destroy()
        invoke.resolve(langs(emptyList()))
      }
    })
  }

  @Command
  fun transcribe(invoke: Invoke) {
    val a = invoke.parseArgs(TranscribeArgs::class.java)
    if (Build.VERSION.SDK_INT < 33 || !a.raw || !SpeechRecognizer.isOnDeviceRecognitionAvailable(activity)) {
      invoke.resolve(text(null))
      return
    }
    activity.runOnUiThread { start(invoke, a) }
  }

  @RequiresApi(33)
  private fun start(invoke: Invoke, a: TranscribeArgs) {
    val file = File(a.path)
    val pfd = try {
      ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    } catch (e: Exception) {
      invoke.resolve(text(null))
      return
    }
    recognizer?.destroy()
    val r = SpeechRecognizer.createOnDeviceSpeechRecognizer(activity)
    recognizer = r
    partial = ""
    val said = StringBuilder()
    var done = false
    val timer = Handler(activity.mainLooper)
    fun finish() {
      if (done) return
      done = true
      timer.removeCallbacksAndMessages(null)
      r.destroy()
      if (recognizer === r) recognizer = null
      try { pfd.close() } catch (_: Exception) {}
      val t = said.toString().trim().ifEmpty { partial.trim() }
      invoke.resolve(text(t.ifEmpty { null }))
    }
    fun first(b: Bundle?): String = b?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
    r.setRecognitionListener(object : RecognitionListener {
      override fun onReadyForSpeech(params: Bundle?) {}
      override fun onBeginningOfSpeech() {}
      override fun onRmsChanged(rmsdB: Float) {}
      override fun onBufferReceived(buffer: ByteArray?) {}
      override fun onEndOfSpeech() {}
      override fun onEvent(eventType: Int, params: Bundle?) {}
      override fun onPartialResults(partialResults: Bundle?) {
        val p = first(partialResults)
        if (p.isNotEmpty()) partial = "$said $p".trim()
      }
      override fun onSegmentResults(segmentResults: Bundle) {
        val s = first(segmentResults)
        if (s.isNotEmpty()) said.append(' ').append(s)
        partial = said.toString().trim()
      }
      override fun onEndOfSegmentedSession() = finish()
      override fun onResults(results: Bundle?) {
        val s = first(results)
        if (s.isNotEmpty()) said.append(' ').append(s)
        finish()
      }
      override fun onError(error: Int) = finish()
    })
    val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
      putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
      putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
      putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true)
      putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE, pfd)
      putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_ENCODING, AudioFormat.ENCODING_PCM_16BIT)
      putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_SAMPLING_RATE, a.rate)
      putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_CHANNEL_COUNT, 1)
      putExtra(RecognizerIntent.EXTRA_SEGMENTED_SESSION, RecognizerIntent.EXTRA_AUDIO_SOURCE)
      a.lang?.takeIf { it.isNotEmpty() }?.let { putExtra(RecognizerIntent.EXTRA_LANGUAGE, it) }
    }
    // a recognizer that never ends (one that ignored the file) is stopped: the note's length twice over, plus 20 s
    val ms = 20_000L + file.length() * 2_000L / (a.rate * 2L)
    timer.postDelayed({ r.stopListening(); finish() }, ms)
    r.startListening(intent)
  }
}
