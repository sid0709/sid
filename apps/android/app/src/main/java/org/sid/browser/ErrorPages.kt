package org.sid.browser

import android.content.Context
import uniffi.sid_mobile.MobileErrorText

/** The words of an error page, in the language of the app. The layout itself comes from the bridge. */
internal object ErrorPages {
    fun text(context: Context, kind: ErrorKind, detail: String, offersHttp: Boolean): MobileErrorText {
        val retry = context.getString(R.string.common_try_again)
        val back = context.getString(R.string.error_go_back)
        if (offersHttp) {
            return MobileErrorText(
                title = context.getString(R.string.error_no_https_title),
                message = context.getString(R.string.error_no_https_message),
                detail = detail,
                retry = retry,
                back = back,
                proceed = context.getString(R.string.error_no_https_proceed),
            )
        }
        val words = when (kind) {
            ErrorKind.Offline -> R.string.error_offline_title to R.string.error_offline_message
            ErrorKind.NotFound -> R.string.error_not_found_title to R.string.error_not_found_message
            ErrorKind.Timeout -> R.string.error_timeout_title to R.string.error_timeout_message
            ErrorKind.ConnectionFailed -> R.string.error_connection_title to R.string.error_connection_message
            ErrorKind.SecureConnection -> R.string.error_certificate_title to R.string.error_certificate_message
            ErrorKind.TooManyRedirects -> R.string.error_redirects_title to R.string.error_redirects_message
            ErrorKind.UnsupportedScheme -> R.string.error_scheme_title to R.string.error_scheme_message
            ErrorKind.BadAddress -> R.string.error_bad_address_title to R.string.error_bad_address_message
            ErrorKind.Other -> R.string.error_other_title to R.string.error_other_message
        }
        return MobileErrorText(
            title = context.getString(words.first),
            message = context.getString(words.second),
            detail = detail,
            retry = retry,
            back = back,
            proceed = "",
        )
    }
}
