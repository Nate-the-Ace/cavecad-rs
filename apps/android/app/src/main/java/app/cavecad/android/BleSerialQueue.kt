package app.cavecad.android

/**
 * Android GATT allows ONE operation at a time. This runs them in order: the next starts only when the previous
 * one is finished (its callback fired) or timed out. Single-threaded by contract (the main thread); the clock is
 * injected as [schedule] (delay, task) -> cancel, so tests can drive it.
 */
class BleSerialQueue(
    private val schedule: (Long, Runnable) -> (() -> Unit),
    private val timeoutMs: Long = 5000,
) {
    class Result(val ok: Boolean, val error: String? = null, val payload: Any? = null)

    /**
     * [key] identifies the operation to [finish]; [start] returns false if the stack refused it.
     * [completesOnStart]: once [start] returned true the operation is done at once (a write without response: some
     * stacks never fire a callback for it), so the next one may begin without waiting.
     */
    class Op(val key: String, val start: () -> Boolean, val onResult: (Result) -> Unit, val completesOnStart: Boolean = false)

    private val waiting = ArrayDeque<Op>()
    private var current: Op? = null
    private var cancelTimer: (() -> Unit)? = null

    val busy: Boolean get() = current != null
    val size: Int get() = waiting.size + (if (current != null) 1 else 0)

    fun enqueue(op: Op) { waiting.addLast(op); pump() }

    /** A callback fired for [key]. Ignored unless it is the running operation (e.g. a late one after a timeout). */
    fun finish(key: String, payload: Any? = null, error: String? = null): Boolean {
        val op = current ?: return false
        if (op.key != key) return false
        current = null
        cancelTimer?.invoke(); cancelTimer = null
        op.onResult(if (error == null) Result(true, null, payload) else Result(false, error))
        pump()
        return true
    }

    /** Fails the running and every waiting operation (the link went away). */
    fun clear(reason: String) {
        val all = ArrayList<Op>()
        current?.let { all.add(it) }
        all.addAll(waiting)
        current = null; waiting.clear()
        cancelTimer?.invoke(); cancelTimer = null
        all.forEach { it.onResult(Result(false, reason)) }
    }

    private fun pump() {
        while (current == null) {
            val op = waiting.removeFirstOrNull() ?: return
            current = op
            cancelTimer = schedule(timeoutMs, Runnable { onTimeout(op) })
            val started = try { op.start() } catch (e: Exception) { false }
            if (!started && current === op) {
                current = null
                cancelTimer?.invoke(); cancelTimer = null
                op.onResult(Result(false, "start-failed"))
            } else if (started && op.completesOnStart && current === op) {
                current = null
                cancelTimer?.invoke(); cancelTimer = null
                op.onResult(Result(true))
            } else return
        }
    }

    private fun onTimeout(op: Op) {
        if (current !== op) return
        current = null; cancelTimer = null
        op.onResult(Result(false, "timeout"))
        pump()
    }
}
