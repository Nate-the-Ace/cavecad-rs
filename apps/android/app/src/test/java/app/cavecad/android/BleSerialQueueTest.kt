package app.cavecad.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BleSerialQueueTest {
    private class Clock {
        var now = 0L
        private class T(val at: Long, val r: Runnable) { var cancelled = false }
        private val timers = ArrayList<T>()
        fun schedule(ms: Long, r: Runnable): () -> Unit { val t = T(now + ms, r); timers.add(t); return { t.cancelled = true } }
        fun advance(ms: Long) {
            val end = now + ms
            while (true) {
                val t = timers.filter { !it.cancelled && it.at <= end }.minByOrNull { it.at } ?: break
                now = t.at; t.cancelled = true; t.r.run()
            }
            now = end
        }
    }

    private val clock = Clock()
    private val q = BleSerialQueue(clock::schedule, 5000)
    private val log = ArrayList<String>()

    private fun op(key: String, startOk: Boolean = true) = BleSerialQueue.Op(key, { log.add("start $key"); startOk }, { r -> log.add("result $key ${if (r.ok) "ok" else r.error}") })

    @Test fun startsOneAtATimeInOrder() {
        q.enqueue(op("a")); q.enqueue(op("b")); q.enqueue(op("c"))
        assertEquals(listOf("start a"), log)
        q.finish("a")
        assertEquals(listOf("start a", "result a ok", "start b"), log)
        q.finish("b"); q.finish("c")
        assertEquals(listOf("start a", "result a ok", "start b", "result b ok", "start c", "result c ok"), log)
        assertFalse(q.busy)
    }

    @Test fun timedOutOpDoesNotBlockNext() {
        q.enqueue(op("a")); q.enqueue(op("b"))
        clock.advance(4999)
        assertEquals(listOf("start a"), log)
        clock.advance(1)
        assertEquals(listOf("start a", "result a timeout", "start b"), log)
        // b gets its own full timeout, and a late callback for a is ignored.
        assertFalse(q.finish("a"))
        assertTrue(q.busy)
        q.finish("b")
        assertEquals("result b ok", log.last())
    }

    @Test fun finishCancelsTimeout() {
        q.enqueue(op("a")); q.finish("a"); clock.advance(10_000)
        assertEquals(listOf("start a", "result a ok"), log)
    }

    @Test fun refusedStartFailsAndMovesOn() {
        q.enqueue(op("a", startOk = false)); q.enqueue(op("b"))
        assertEquals(listOf("start a", "result a start-failed", "start b"), log)
    }

    @Test fun wrongKeyIsIgnored() {
        q.enqueue(op("a"))
        assertFalse(q.finish("zzz"))
        assertEquals(listOf("start a"), log)
    }

    @Test fun clearFailsRunningAndWaiting() {
        q.enqueue(op("a")); q.enqueue(op("b"))
        q.clear("disconnected")
        assertEquals(listOf("start a", "result a disconnected", "result b disconnected"), log)
        assertFalse(q.busy)
        clock.advance(10_000)
        assertEquals(3, log.size)
    }

    @Test fun payloadReachesResult() {
        var got: Any? = null
        q.enqueue(BleSerialQueue.Op("r", { true }, { got = it.payload }))
        q.finish("r", payload = "x")
        assertEquals("x", got)
    }

    @Test fun completesOnStartOpDoesNotBlockTheNext() {
        q.enqueue(BleSerialQueue.Op("w", { log.add("start w"); true }, { r -> log.add("result w ${r.ok}") }, completesOnStart = true))
        q.enqueue(op("next"))
        assertEquals(listOf("start w", "result w true", "start next"), log)
        assertEquals(1, q.size)
        clock.advance(10_000)
        assertTrue(log.contains("result next timeout")) // the first one left no stale timer behind
        assertFalse(log.contains("result w false"))
    }

    @Test fun completesOnStartStillFailsWhenRefused() {
        q.enqueue(BleSerialQueue.Op("w", { false }, { r -> log.add("result w ${r.error}") }, completesOnStart = true))
        assertEquals(listOf("result w start-failed"), log)
    }
}
