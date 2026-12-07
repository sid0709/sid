package org.sid.browser

import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class AccountHttpTest {
    @Test
    fun accountRequestsUseTlsExceptOnLocalLoopback() {
        assertNotNull(accountHttpUrl("https://sync.example/v1/sync"))
        assertNotNull(accountHttpUrl("http://[::1]:8080/v1/account"))
        assertNotNull(accountHttpUrl("http://localhost:8080/v1/account"))
        assertNotNull(accountHttpUrl("http://sid.localhost:8080/v1/account"))
        assertNull(accountHttpUrl("http://localhost.example/v1/account"))
        assertNull(accountHttpUrl("http://192.168.1.4/v1/account"))
        assertNull(accountHttpUrl("https://user:password@sync.example/"))
        assertNull(accountHttpUrl("file:///tmp/session"))
    }
}
