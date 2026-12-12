// The station cards on Android (estimated): the AprilTag detector through the NDK (apriltag_jni.c), each exact
// read with a decision margin of 50 or more accepted as CURRENT, FORWARD or REAR. A card's distance comes from its
// printed glyph (GLYPH_SIDE_M, as StationCards' StationCard.glyphSide) and the camera's focal length; its place in ARCore's
// world from the camera's pose. Sightings are summarised as cave-depth's CardSeen (median point, spread), and a card
// is accepted once STEADY_SECONDS of good sightings have gone by (as StationCards' CardSteady).
package app.cavecad.clipcamera

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.View
import com.google.ar.core.Pose

object CardFinder {
    init { System.loadLibrary("cardfinder") }

    @JvmStatic external fun detect(grey: ByteArray, w: Int, h: Int): FloatArray

    const val CURRENT = 2
    const val FORWARD = 12
    const val REAR = 26
    val WORDS = mapOf(CURRENT to "CURRENT", FORWARD to "FORWARD", REAR to "REAR")
    /** The printed glyph's black square, edge to edge, metres (StationCards' StationCard.glyphSide). */
    const val GLYPH_SIDE_M = 0.0762
    /** A read below this decision margin is not a card (StationCards' StationCard.minMargin). */
    const val MIN_MARGIN = 50.0
    /** Seconds of good sightings that accept a card (StationCards' CardSteady.seconds). */
    const val STEADY_SECONDS = 0.5

    /** One card seen in one image: its id, image corners and centre, and its place in ARCore's world. */
    class Seen(val id: Int, val corners: FloatArray, val cx: Float, val cy: Float, val point: DoubleArray)

    /** The cards in an 8-bit image, placed by their printed size and the camera's pose (ARCore camera: y up, looking down -z). */
    fun find(grey: ByteArray, w: Int, h: Int, f: FloatArray, c: FloatArray, pose: Pose): List<Seen> {
        val raw = detect(grey, w, h)
        val out = ArrayList<Seen>()
        var i = 0
        while (i + 12 < raw.size) {
            val id = raw[i].toInt()
            if (raw[i + 1].toInt() == 0 && raw[i + 2] >= MIN_MARGIN && WORDS.containsKey(id)) {
                val p = FloatArray(8) { raw[i + 5 + it] }
                var side = 0.0
                for (k in 0 until 4) {
                    side += Math.hypot((p[(2 * k + 2) % 8] - p[2 * k]).toDouble(), (p[(2 * k + 3) % 8] - p[2 * k + 1]).toDouble()) / 4
                }
                if (side > 4) {
                    val range = f[0] * GLYPH_SIDE_M / side
                    val dx = (raw[i + 3] - c[0]) / f[0]
                    val dy = -(raw[i + 4] - c[1]) / f[1]
                    val n = Math.sqrt((dx * dx + dy * dy + 1).toDouble())
                    val local = floatArrayOf((dx / n * range).toFloat(), (dy / n * range).toFloat(), (-1 / n * range).toFloat())
                    val world = pose.transformPoint(local)
                    out.add(Seen(id, p, raw[i + 3], raw[i + 4], doubleArrayOf(world[0].toDouble(), world[1].toDouble(), world[2].toDouble())))
                }
            }
            i += 13
        }
        return out
    }

    /** Every card's sightings during the clip: its CardSeen summary and when it was accepted. */
    class Tracker {
        private val seen = HashMap<Int, ArrayList<Pair<Double, DoubleArray>>>()
        val accepted = HashMap<Int, Double>()

        fun add(s: Seen, t: Double) {
            val list = seen.getOrPut(s.id) { ArrayList() }
            list.add(t to s.point)
            val times = list.map { it.first }
            if (!accepted.containsKey(s.id) && times.size >= 3 && times.maxOrNull()!! - times.minOrNull()!! >= STEADY_SECONDS) accepted[s.id] = t
        }

        private fun median(v: List<Double>): Double = v.sorted()[v.size / 2]

        /** The header's `cards`: cave-depth CardSeen JSON (median point, spread), accepted cards only. */
        fun cardsJson(): String = seen.filterKeys { accepted.containsKey(it) }.entries.sortedBy { it.key }.joinToString(",", "[", "]") { (id, list) ->
            val m = DoubleArray(3) { k -> median(list.map { it.second[k] }) }
            val spread = list.maxOf { Math.sqrt((0 until 3).sumOf { k -> (it.second[k] - m[k]) * (it.second[k] - m[k]) }) }
            "{\"id\":$id,\"word\":\"${WORDS[id]}\",\"point\":[${m[0]},${m[1]},${m[2]}],\"corners\":[],\"sightings\":${list.size},\"spread_m\":$spread}"
        }

        /** The header's `card_times`: when each card was accepted. */
        fun timesJson(): String = accepted.entries.sortedBy { it.key }.joinToString(",", "[", "]") { "[${it.key},${it.value}]" }
    }

    /** The recording screen's card outlines (yellow steadying, green ✓ accepted) and the missing-card hint. */
    class Overlay(context: Context) : View(context) {
        private val paint = Paint().apply { style = Paint.Style.STROKE; strokeWidth = 6f }
        private val text = Paint().apply { textSize = 40f; color = Color.WHITE; isAntiAlias = true }
        private var boxes: List<Pair<FloatArray, String>> = emptyList()
        private var hint: List<String> = emptyList()

        /** `shown`: each found card's corners on the screen (worked out on the GL thread, while its frame was current). */
        fun show(found: List<Seen>, shown: List<FloatArray>, accepted: Set<Int>, labels: Map<Int, String>) {
            boxes = found.mapIndexed { i, s ->
                shown[i] to "${WORDS[s.id]} · ${labels[s.id] ?: ""}${if (accepted.contains(s.id)) " ✓" else ""}"
            }
            hint = listOf(CURRENT, FORWARD, REAR).filter { !accepted.contains(it) && !labels[it].isNullOrEmpty() }
                .map { if (it == CURRENT) "CURRENT: show the card on ${labels[it]}" else "${WORDS[it]}: turn toward ${labels[it]}" }
            invalidate()
        }

        override fun onDraw(c: Canvas) {
            for ((v, label) in boxes) {
                paint.color = if (label.endsWith("✓")) Color.GREEN else Color.YELLOW
                for (k in 0 until 4) c.drawLine(v[2 * k], v[2 * k + 1], v[(2 * k + 2) % 8], v[(2 * k + 3) % 8], paint)
                c.drawText(label, v[0], v[1] - 12, text)
            }
            hint.forEachIndexed { i, line -> c.drawText(line, 32f, height - 260f + i * 48, text) }
        }
    }
}
