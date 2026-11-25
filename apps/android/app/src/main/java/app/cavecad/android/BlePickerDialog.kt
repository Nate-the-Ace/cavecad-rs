package app.cavecad.android

import android.app.Activity
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.ArrayAdapter
import android.widget.FrameLayout
import android.widget.ListView
import android.widget.TextView
import androidx.appcompat.app.AlertDialog

/** The modal device chooser: lists what the scan found (name, RSSI), live; Cancel or a tap ends it. */
class BlePickerDialog(private val activity: Activity, private val onChoose: (String?) -> Unit) {
    class Entry(val address: String, var name: String, var rssi: Int)

    private val entries = ArrayList<Entry>()
    private var answered = false
    private var dialog: AlertDialog? = null
    private lateinit var adapter: ArrayAdapter<Entry>

    fun show() {
        val dp = activity.resources.displayMetrics.density
        adapter = object : ArrayAdapter<Entry>(activity, android.R.layout.simple_list_item_2, android.R.id.text1, entries) {
            override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
                val v = super.getView(position, convertView, parent)
                val e = entries[position]
                v.findViewById<TextView>(android.R.id.text1).text = e.name.ifEmpty { "(unnamed)" }
                v.findViewById<TextView>(android.R.id.text2).text = "${e.address}  ·  ${e.rssi} dBm"
                return v
            }
        }
        val list = ListView(activity).apply {
            adapter = this@BlePickerDialog.adapter
            setOnItemClickListener { _, _, i, _ -> choose(entries[i].address) }
        }
        val empty = TextView(activity).apply {
            text = "Looking for instruments…"
            gravity = Gravity.CENTER
            setPadding(0, (24 * dp).toInt(), 0, (24 * dp).toInt())
        }
        list.emptyView = empty
        val box = FrameLayout(activity).apply {
            minimumHeight = (180 * dp).toInt()
            addView(list, FrameLayout.LayoutParams(-1, -2))
            addView(empty, FrameLayout.LayoutParams(-1, -2, Gravity.CENTER))
        }
        dialog = AlertDialog.Builder(activity)
            .setTitle("Choose an instrument")
            .setView(box)
            .setNegativeButton("Cancel") { _, _ -> choose(null) }
            .setOnCancelListener { choose(null) }
            .create().also { it.setCanceledOnTouchOutside(false); it.show() }
    }

    /** A scan result: adds a row, or refreshes the name/RSSI of a known one. */
    fun update(address: String, name: String, rssi: Int) {
        val e = entries.firstOrNull { it.address == address }
        if (e == null) entries.add(Entry(address, name, rssi)) else { if (name.isNotEmpty()) e.name = name; e.rssi = rssi }
        adapter.notifyDataSetChanged()
    }

    /** Closes without answering (the capability already answered the call). */
    fun dismissSilently() {
        answered = true
        dialog?.dismiss(); dialog = null
    }

    private fun choose(address: String?) {
        if (answered) return
        answered = true
        dialog?.dismiss(); dialog = null
        onChoose(address)
    }
}
