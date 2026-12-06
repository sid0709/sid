package org.sid.browser

/** What went wrong with a page load, in words a person understands. */
internal enum class ErrorKind {
    Offline,
    NotFound,
    Timeout,
    ConnectionFailed,
    SecureConnection,
    TooManyRedirects,
    UnsupportedScheme,
    BadAddress,
    Other,
}

/** Maps `WebViewClient.ERROR_*` codes to kinds. The codes are copied here so no Android class is needed. */
internal object WebErrors {
    const val HOST_LOOKUP = -2
    const val CONNECT = -6
    const val IO = -7
    const val TIMEOUT = -8
    const val REDIRECT_LOOP = -9
    const val UNSUPPORTED_SCHEME = -10
    const val FAILED_SSL_HANDSHAKE = -11
    const val BAD_URL = -12

    /** `online` is whether the device has a network at all: without one every network failure is "offline". */
    fun kind(code: Int, online: Boolean): ErrorKind = when (code) {
        HOST_LOOKUP -> if (online) ErrorKind.NotFound else ErrorKind.Offline
        CONNECT, IO -> if (online) ErrorKind.ConnectionFailed else ErrorKind.Offline
        TIMEOUT -> if (online) ErrorKind.Timeout else ErrorKind.Offline
        REDIRECT_LOOP -> ErrorKind.TooManyRedirects
        UNSUPPORTED_SCHEME -> ErrorKind.UnsupportedScheme
        FAILED_SSL_HANDSHAKE -> ErrorKind.SecureConnection
        BAD_URL -> ErrorKind.BadAddress
        else -> ErrorKind.Other
    }
}
