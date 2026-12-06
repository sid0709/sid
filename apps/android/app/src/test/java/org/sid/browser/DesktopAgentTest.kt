package org.sid.browser

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DesktopAgentTest {
    private val phone = "Mozilla/5.0 (Linux; Android 14; Pixel 8 Build/UD1A.231105.004; wv) " +
        "AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/124.0.6367.82 Mobile Safari/537.36"
    private val tablet = "Mozilla/5.0 (Linux; Android 13; SM-X710 Build/TP1A.220624.014; wv) " +
        "AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/120.0.6099.230 Safari/537.36"
    private val oldPhone = "Mozilla/5.0 (Linux; Android 8.0.0; Nexus 5X Build/OPR6.170623.013) " +
        "AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/60.0.3112.107 Mobile Safari/537.36"
    private val desktop = "Mozilla/5.0 (X11; Linux x86_64) " +
        "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36"

    @Test
    fun a_phone_agent_becomes_a_linux_desktop_agent() {
        assertEquals(
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) " +
                "Chrome/124.0.6367.82 Safari/537.36",
            DesktopAgent.from(phone),
        )
    }

    @Test
    fun a_tablet_agent_without_mobile_loses_only_the_platform_and_the_version_token() {
        assertEquals(
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) " +
                "Chrome/120.0.6099.230 Safari/537.36",
            DesktopAgent.from(tablet),
        )
    }

    @Test
    fun an_older_agent_without_the_wv_marker_is_converted_too() {
        assertEquals(
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) " +
                "Chrome/60.0.3112.107 Safari/537.36",
            DesktopAgent.from(oldPhone),
        )
    }

    @Test
    fun no_phone_part_is_left() {
        for (agent in listOf(phone, tablet, oldPhone)) {
            val converted = DesktopAgent.from(agent)
            for (part in listOf("Android", "Mobile", "Version/", "wv", "Build/")) {
                assertFalse("$part is still in: $converted", converted.contains(part))
            }
            assertTrue(converted.startsWith("Mozilla/5.0 (X11; Linux x86_64) "))
        }
    }

    @Test
    fun the_chrome_version_is_kept_whole() {
        assertTrue(DesktopAgent.from(phone).contains("Chrome/124.0.6367.82 "))
    }

    @Test
    fun a_desktop_agent_comes_back_unchanged() {
        assertEquals(desktop, DesktopAgent.from(desktop))
    }

    @Test
    fun converting_twice_changes_nothing() {
        for (agent in listOf(phone, tablet, oldPhone, desktop)) {
            val once = DesktopAgent.from(agent)
            assertEquals(once, DesktopAgent.from(once))
        }
    }

    @Test
    fun an_empty_agent_stays_empty() {
        assertEquals("", DesktopAgent.from(""))
    }
}
