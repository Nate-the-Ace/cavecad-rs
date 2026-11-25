package app.cavecad.android

import android.content.pm.PackageManager
import android.content.res.Configuration
import android.os.Build
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.View
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : AppCompatActivity() {
    private lateinit var web: android.webkit.WebView
    private lateinit var caves: CavesView
    private lateinit var tabRow: LinearLayout
    private lateinit var pal: Palette
    private val bridge = Bridge()
    private val model = ShellModel()

    private lateinit var ble: BleCapability
    private var permissionDone: ((Boolean) -> Unit)? = null

    private val blePermissions = object : BlePermissions {
        private val needed get() = BlePermissions.needed(Build.VERSION.SDK_INT)
        override fun granted() = needed.all { checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }
        override fun request(done: (Boolean) -> Unit) {
            permissionDone?.invoke(false) // a newer ask supersedes an unanswered one
            permissionDone = done
            requestPermissions(needed, REQUEST_BLE)
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != REQUEST_BLE) return
        val done = permissionDone; permissionDone = null
        done?.invoke(grantResults.isNotEmpty() && grantResults.all { it == PackageManager.PERMISSION_GRANTED })
    }

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        val dark = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
        pal = Palette(dark)
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        WindowCompat.getInsetsController(window, window.decorView).apply {
            isAppearanceLightStatusBars = !dark
            isAppearanceLightNavigationBars = !dark
        }

        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(pal.background) }
        tabRow = LinearLayout(this).apply { setPadding(dp(8), dp(6), dp(8), dp(6)) }
        val scroller = HorizontalScrollView(this).apply {
            isHorizontalScrollBarEnabled = false
            setBackgroundColor(pal.bar)
            addView(tabRow, FrameLayout.LayoutParams(-2, -2))
        }
        root.addView(scroller, LinearLayout.LayoutParams(-1, -2))

        web = WebHost.create(this, bridge)
        caves = CavesView(this, model, bridge, pal)
        val stack = FrameLayout(this)
        stack.addView(web, FrameLayout.LayoutParams(-1, -1))
        stack.addView(caves, FrameLayout.LayoutParams(-1, -1))
        root.addView(stack, LinearLayout.LayoutParams(-1, 0, 1f))
        setContentView(root)

        // Status bar inset on top (above the tab row), navigation bar and keyboard at the bottom; the web gets no extra top gap.
        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.ime())
            v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            scroller.setBackgroundColor(pal.bar)
            WindowInsetsCompat.CONSUMED
        }

        bridge.register(ScreensCapability(model))
        bridge.register(AppCapability(model))
        bridge.register(ShelfCapability(model))
        ble = BleCapability(this, blePermissions)
        bridge.register(ble)
        bridge.register(HapticsCapability(AndroidVibrate(this)))
        bridge.register(KeepAwakeCapability { on ->
            runOnUiThread {
                if (on) window.addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                else window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
        })
        model.emit = { ns, type, data -> bridge.emit(ns, type, data) }
        model.onChange = { render() }
        bridge.onPageLoaded = { WebHost.announce(bridge) }
        render()
        WebHost.announce(bridge)

        if (savedInstanceState == null) WebHost.load(web) else web.restoreState(savedInstanceState)
    }

    private fun render() {
        tabRow.removeAllViews()
        tabRow.addView(chip("Caves", model.showingCaves) { model.showCaves() })
        model.all.forEach { t -> tabRow.addView(chip(t.title, !model.showingCaves && model.selected == t.id, !model.locked) { model.select(t.id) }) }
        caves.refresh()
        caves.visibility = if (model.showingCaves) View.VISIBLE else View.GONE
    }

    private fun chip(title: String, on: Boolean, enabled: Boolean = true, action: () -> Unit) = TextView(this).apply {
        text = title
        isEnabled = enabled
        alpha = if (enabled) 1f else 0.4f
        gravity = android.view.Gravity.CENTER
        minHeight = dp(44)
        setPadding(dp(16), 0, dp(16), 0)
        setTextSize(android.util.TypedValue.COMPLEX_UNIT_SP, 15f)
        setTextColor(if (on) Color.WHITE else pal.text)
        setTypeface(typeface, if (on) android.graphics.Typeface.BOLD else android.graphics.Typeface.NORMAL)
        background = GradientDrawable().apply { cornerRadius = dp(22).toFloat(); setColor(if (on) pal.accent else pal.chip) }
        layoutParams = LinearLayout.LayoutParams(-2, dp(44)).apply { rightMargin = dp(4) }
        setOnClickListener { if (enabled) action() }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        web.saveState(outState)
    }

    @Deprecated("back goes to the previous screen when Caves is showing, then through the page history")
    override fun onBackPressed() {
        if (model.locked) super.onBackPressed() // locked: nothing to go back to, leave the app
        else if (model.showingCaves) model.all.firstOrNull { it.id == model.selected }?.let { model.select(it.id) } ?: run { model.showingCaves = false; render() }
        else if (web.canGoBack()) web.goBack() else super.onBackPressed()
    }

    override fun onDestroy() {
        ble.shutdown()
        web.destroy()
        super.onDestroy()
    }

    companion object { private const val REQUEST_BLE = 4242 }
}
