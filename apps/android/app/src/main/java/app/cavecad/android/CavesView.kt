package app.cavecad.android

import android.app.AlertDialog
import android.content.Context
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/** The shelf: kept caves, samples, and a New cave button. Shown over the WebView while "Caves" is selected. */
class CavesView(context: Context, private val model: ShellModel, private val bridge: Bridge, private val pal: Palette) :
    ScrollView(context) {
    private val column = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }

    init {
        setBackgroundColor(pal.background)
        val p = dp(16)
        column.setPadding(p, p, p, p)
        addView(column, LayoutParams(-1, -2))
        isClickable = true // swallow touches so the page underneath stays inert
        refresh()
    }

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()

    fun refresh() {
        column.removeAllViews()
        if (model.locked) column.addView(TextView(context).apply {
            text = model.gateMessage ?: "Pick or start a cave to continue"
            setTextColor(0xFFFFFFFF.toInt()); setTypeface(typeface, Typeface.BOLD)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 17f); setPadding(dp(16), dp(14), dp(16), dp(14))
            background = GradientDrawable().apply { cornerRadius = dp(12).toFloat(); setColor(pal.accent) }
        }, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(12) })
        column.addView(Button(context).apply {
            text = "New cave"
            isAllCaps = false
            minHeight = dp(48)
            setTextColor(0xFFFFFFFF.toInt())
            background = GradientDrawable().apply { cornerRadius = dp(24).toFloat(); setColor(pal.accent) }
            setOnClickListener { model.startNewCave() }
        }, LinearLayout.LayoutParams(-1, -2))
        header("Kept")
        if (model.caves.isEmpty()) {
            column.addView(TextView(context).apply {
                text = "No caves kept yet. Start one, or open a sample."
                setTextColor(pal.secondary); setPadding(0, dp(8), 0, dp(8))
            })
        } else model.caves.forEach { row(it, kept = true) }
        header("Samples")
        model.samples.forEach { row(it, kept = false) }
    }

    private fun header(t: String) = column.addView(TextView(context).apply {
        text = t; setTextColor(pal.secondary); setTypeface(typeface, Typeface.BOLD)
        setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f); setPadding(0, dp(20), 0, dp(4))
    })

    private fun row(c: CaveRow, kept: Boolean) {
        val r = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            minimumHeight = dp(56); setPadding(dp(4), dp(8), dp(4), dp(8))
            isClickable = true; isLongClickable = kept
            val ta = context.obtainStyledAttributes(intArrayOf(android.R.attr.selectableItemBackground))
            foreground = ta.getDrawable(0); ta.recycle()
        }
        val title = LinearLayout(context).apply { gravity = Gravity.CENTER_VERTICAL }
        title.addView(TextView(context).apply {
            text = c.name; setTextColor(pal.text); setTextSize(TypedValue.COMPLEX_UNIT_SP, 17f)
        })
        if (c.favorite) title.addView(TextView(context).apply { text = "  ★"; setTextColor(0xFFF5B301.toInt()) })
        if (c.openNow) title.addView(TextView(context).apply {
            text = "open now"; setTextColor(pal.accent); setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            setPadding(dp(8), dp(2), dp(8), dp(2))
            val lp = LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(8) }
            layoutParams = lp
            background = GradientDrawable().apply { cornerRadius = dp(10).toFloat(); setStroke(dp(1), pal.accent) }
        })
        r.addView(title)
        if (c.subtitle.isNotEmpty()) r.addView(TextView(context).apply {
            text = c.subtitle; setTextColor(pal.secondary); setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
        })
        r.setOnClickListener {
            model.openCave(c.id)
        }
        if (kept) r.setOnLongClickListener { confirmForget(c); true }
        column.addView(r, LinearLayout.LayoutParams(-1, -2))
    }

    private fun confirmForget(c: CaveRow) {
        AlertDialog.Builder(context)
            .setTitle("Forget ${c.name}?")
            .setMessage("This removes the copy this app keeps. Files you exported are not touched.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Forget") { _, _ -> bridge.emit("shelf", "forgetCave", mapOf("id" to c.id)) }
            .show()
    }
}

/** Colours that follow the system night mode. */
class Palette(val dark: Boolean) {
    val background = if (dark) 0xFF000000.toInt() else 0xFFFFFFFF.toInt()
    val bar = if (dark) 0xFF1C1C1E.toInt() else 0xFFF2F2F7.toInt()
    val text = if (dark) 0xFFFFFFFF.toInt() else 0xFF000000.toInt()
    val secondary = if (dark) 0xFF9A9AA0.toInt() else 0xFF6B6B70.toInt()
    val accent = 0xFF0A84FF.toInt()
    val chip = if (dark) 0x33FFFFFF else 0x26808080
}
