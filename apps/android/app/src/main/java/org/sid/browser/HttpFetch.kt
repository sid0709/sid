package org.sid.browser

import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL

/** Reads at most `limit` bytes; null when the stream has more (what was read is not a whole answer). */
internal fun readAtMost(stream: InputStream, limit: Int): ByteArray? {
    val out = ByteArrayOutputStream()
    val buffer = ByteArray(16 * 1024)
    while (true) {
        val count = stream.read(buffer)
        if (count < 0) break
        if (out.size() + count > limit) return null
        out.write(buffer, 0, count)
    }
    return out.toByteArray()
}

/** The answer of a search engine's suggestion address: small, public, no cookies, no redirects. */
internal object SuggestionFetch {
    private const val TIMEOUT_MS = 4_000
    private const val MOST_BYTES = 64 * 1024

    /** The body of the answer, or null when anything is not as expected. Blocking: call off the main thread. */
    fun get(address: String): String? {
        if (!address.startsWith("https://")) return null
        var connection: HttpURLConnection? = null
        return try {
            val opened = URL(address).openConnection() as HttpURLConnection
            connection = opened
            opened.connectTimeout = TIMEOUT_MS
            opened.readTimeout = TIMEOUT_MS
            opened.instanceFollowRedirects = false
            opened.requestMethod = "GET"
            opened.setRequestProperty("Accept", "application/json")
            if (opened.responseCode != HttpURLConnection.HTTP_OK) {
                null
            } else {
                opened.inputStream.use { stream -> readAtMost(stream, MOST_BYTES) }?.toString(Charsets.UTF_8)
            }
        } catch (error: IOException) {
            null
        } catch (error: RuntimeException) {
            null
        } finally {
            connection?.disconnect()
        }
    }
}
