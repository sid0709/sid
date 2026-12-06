package org.sid.browser

import java.io.ByteArrayOutputStream
import java.io.IOException
import java.net.Proxy
import java.util.concurrent.TimeUnit
import okhttp3.CookieJar
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import uniffi.sid_mobile.MobileAccountRequest
import uniffi.sid_mobile.MobileAccountResponse
import uniffi.sid_mobile.MobileAccountTransport
import uniffi.sid_mobile.SyncException

internal class AccountHttp : MobileAccountTransport {
    private val remote = OkHttpClient.Builder()
        .followRedirects(false)
        .followSslRedirects(false)
        .cookieJar(CookieJar.NO_COOKIES)
        .retryOnConnectionFailure(false)
        .build()

    private val local = remote.newBuilder().proxy(Proxy.NO_PROXY).build()

    override fun request(request: MobileAccountRequest): MobileAccountResponse {
        val url = accountHttpUrl(request.url) ?: throw SyncException.Unavailable()
        val body = when (request.method) {
            "POST", "PUT", "PATCH" -> request.body.toRequestBody()
            "GET", "DELETE" -> null
            else -> throw SyncException.Unavailable()
        }
        val call = try {
            val builder = Request.Builder().url(url).method(request.method, body)
            request.headers.forEach { (name, value) -> builder.header(name, value) }
            val client = if (isLoopback(url.host)) local else remote
            client.newCall(builder.build())
        } catch (_: IllegalArgumentException) {
            throw SyncException.Unavailable()
        }
        call.timeout().timeout(request.timeoutSeconds.toLong().coerceAtLeast(1L), TimeUnit.SECONDS)
        return try {
            call.execute().use { response ->
                val headers = response.headers.toMultimap().mapValues { (_, values) -> values.joinToString(", ") }
                val bytes = response.body?.byteStream()?.use { input ->
                    val output = ByteArrayOutputStream()
                    val buffer = ByteArray(8192)
                    while (true) {
                        val read = input.read(buffer)
                        if (read == -1) break
                        if (output.size() + read > MAX_RESPONSE_BYTES) throw IOException("Account response is too large")
                        output.write(buffer, 0, read)
                    }
                    output.toByteArray()
                } ?: ByteArray(0)
                MobileAccountResponse(response.code.toUShort(), headers, bytes)
            }
        } catch (_: IOException) {
            throw SyncException.Unavailable()
        }
    }

    private companion object {
        const val MAX_RESPONSE_BYTES = 128 * 1024 * 1024
    }
}

internal fun accountHttpUrl(value: String): HttpUrl? = value.toHttpUrlOrNull()?.takeIf { url ->
    url.encodedUsername.isEmpty() && url.encodedPassword.isEmpty() && url.fragment == null &&
        (url.isHttps || isLoopback(url.host))
}

private fun isLoopback(host: String): Boolean = host in setOf("localhost", "127.0.0.1", "::1")
