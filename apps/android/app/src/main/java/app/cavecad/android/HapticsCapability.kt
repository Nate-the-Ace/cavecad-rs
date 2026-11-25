package app.cavecad.android

import android.content.Context
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager

/** What the web asks for (`haptics` `tap {kind}`); anything else is ignored. */
enum class HapticKind {
    Shot, Success, Warning;

    companion object {
        fun parse(word: String?): HapticKind? = when (word) {
            "shot" -> Shot
            "success" -> Success
            "warning" -> Warning
            else -> null
        }
    }
}

/** The vibration motor behind a seam so JVM tests need no device. */
fun interface Vibrate { fun play(kind: HapticKind) }

/** Real vibrations. Silent no-op if the phone has no vibrator; never throws. */
class AndroidVibrate(context: Context) : Vibrate {
    private val vibrator: Vibrator? = try {
        if (Build.VERSION.SDK_INT >= 31)
            (context.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as? VibratorManager)?.defaultVibrator
        else @Suppress("DEPRECATION") (context.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator)
    } catch (_: Exception) { null }

    override fun play(kind: HapticKind) {
        val v = vibrator ?: return
        if (!v.hasVibrator()) return
        val effect = when (kind) {
            // minSdk is 29, so the predefined effects exist; they are the phone's own tuned tick and click.
            HapticKind.Shot -> VibrationEffect.createPredefined(VibrationEffect.EFFECT_TICK)
            HapticKind.Success -> VibrationEffect.createPredefined(VibrationEffect.EFFECT_CLICK)
            // Double pulse: wait 0, buzz 40, pause 70, buzz 40.
            HapticKind.Warning -> VibrationEffect.createWaveform(longArrayOf(0, 40, 70, 40), intArrayOf(0, 160, 0, 160), -1)
        }
        try { v.vibrate(effect) } catch (_: Exception) {}
    }
}

class HapticsCapability(private val vibrate: Vibrate) : BridgeCapability {
    override val namespace = "haptics"
    override fun handle(call: Call, bridge: Bridge) {
        HapticKind.parse(call.data.optString("kind"))?.let { vibrate.play(it) }
        call.succeed()
    }
}
