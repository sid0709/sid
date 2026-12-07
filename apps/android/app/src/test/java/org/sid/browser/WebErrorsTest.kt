package org.sid.browser

import org.junit.Assert.assertEquals
import org.junit.Test

class WebErrorsTest {
    @Test
    fun the_copied_codes_are_the_ones_webviewclient_documents() {
        assertEquals(-2, WebErrors.HOST_LOOKUP)
        assertEquals(-6, WebErrors.CONNECT)
        assertEquals(-7, WebErrors.IO)
        assertEquals(-8, WebErrors.TIMEOUT)
        assertEquals(-9, WebErrors.REDIRECT_LOOP)
        assertEquals(-10, WebErrors.UNSUPPORTED_SCHEME)
        assertEquals(-11, WebErrors.FAILED_SSL_HANDSHAKE)
        assertEquals(-12, WebErrors.BAD_URL)
    }

    @Test
    fun with_a_network_a_failure_says_what_failed() {
        assertEquals(ErrorKind.NotFound, WebErrors.kind(WebErrors.HOST_LOOKUP, online = true))
        assertEquals(ErrorKind.ConnectionFailed, WebErrors.kind(WebErrors.CONNECT, online = true))
        assertEquals(ErrorKind.ConnectionFailed, WebErrors.kind(WebErrors.IO, online = true))
        assertEquals(ErrorKind.Timeout, WebErrors.kind(WebErrors.TIMEOUT, online = true))
    }

    @Test
    fun without_a_network_every_network_failure_is_offline() {
        for (code in listOf(WebErrors.HOST_LOOKUP, WebErrors.CONNECT, WebErrors.IO, WebErrors.TIMEOUT)) {
            assertEquals("code $code", ErrorKind.Offline, WebErrors.kind(code, online = false))
        }
    }

    @Test
    fun failures_that_are_not_about_the_network_do_not_depend_on_being_online() {
        val expected = mapOf(
            WebErrors.REDIRECT_LOOP to ErrorKind.TooManyRedirects,
            WebErrors.UNSUPPORTED_SCHEME to ErrorKind.UnsupportedScheme,
            WebErrors.FAILED_SSL_HANDSHAKE to ErrorKind.SecureConnection,
            WebErrors.BAD_URL to ErrorKind.BadAddress,
        )
        for ((code, kind) in expected) {
            assertEquals("online, code $code", kind, WebErrors.kind(code, online = true))
            assertEquals("offline, code $code", kind, WebErrors.kind(code, online = false))
        }
    }

    @Test
    fun every_other_code_is_other() {
        // ERROR_UNKNOWN, UNSUPPORTED_AUTH_SCHEME, AUTHENTICATION, PROXY_AUTHENTICATION, FILE,
        // FILE_NOT_FOUND, TOO_MANY_REQUESTS, UNSAFE_RESOURCE, then values that are no code at all.
        val others = listOf(-1, -3, -4, -5, -13, -14, -15, -16, 0, 1, 404, Int.MIN_VALUE, Int.MAX_VALUE)
        for (code in others) {
            assertEquals("online, code $code", ErrorKind.Other, WebErrors.kind(code, online = true))
            assertEquals("offline, code $code", ErrorKind.Other, WebErrors.kind(code, online = false))
        }
    }
}
