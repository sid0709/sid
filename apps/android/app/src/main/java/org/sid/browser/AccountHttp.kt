package org.sid.browser

import java.io.IOException
import java.net.InetAddress
import java.net.Proxy
import java.util.concurrent.TimeUnit
import okhttp3.CookieJar
import okhttp3.Dns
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

    private val local = remote.newBuilder()
        .proxy(Proxy.NO_PROXY)
        // OkHttp 4's Dns is a plain interface (a fun interface only from 5.0), so a lambda does not convert.
        .dns(object : Dns {
            override fun lookup(hostname: String): List<InetAddress> =
                if (isLocalName(hostname)) {
                    listOf(InetAddress.getByAddress(byteArrayOf(127, 0, 0, 1)), InetAddress.getLoopbackAddress()).distinct()
                } else {
                    Dns.SYSTEM.lookup(hostname)
                }
        })
        .build()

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
                    readAtMost(input, MAX_RESPONSE_BYTES) ?: throw IOException("Account response is too large")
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

private fun isLocalName(host: String): Boolean = host == "localhost" || host.endsWith(".localhost")

private fun isLoopback(host: String): Boolean = isLocalName(host) || host == "127.0.0.1" || host == "::1"
