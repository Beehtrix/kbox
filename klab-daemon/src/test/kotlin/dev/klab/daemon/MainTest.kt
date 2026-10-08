package dev.klab.daemon

import kotlin.test.Test
import kotlin.test.assertEquals

class MainTest {
    @Test
    fun greetingIsCorrect() {
        assertEquals("Hello from klab-daemon!", greeting())
    }
}
