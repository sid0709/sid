import Foundation

/// Maps what WebKit reports for a failed load (`NSURLError` codes) to kinds, as Android does with `ERROR_*`.
enum WebErrors {
    /// Codes that mean the site's certificate or secure handshake was refused.
    static let secureCodes: Set<Int> = [
        NSURLErrorSecureConnectionFailed, NSURLErrorServerCertificateHasBadDate, NSURLErrorServerCertificateUntrusted,
        NSURLErrorServerCertificateHasUnknownRoot, NSURLErrorServerCertificateNotYetValid,
        NSURLErrorClientCertificateRejected, NSURLErrorClientCertificateRequired,
    ]

    /// `online` is whether the device has a network at all: without one every network failure is "offline".
    static func kind(code: Int, online: Bool) -> ErrorKind {
        switch code {
        case NSURLErrorNotConnectedToInternet, NSURLErrorDataNotAllowed, NSURLErrorInternationalRoamingOff,
             NSURLErrorCallIsActive:
            return .offline
        case NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed:
            return online ? .notFound : .offline
        case NSURLErrorCannotConnectToHost, NSURLErrorNetworkConnectionLost:
            return online ? .connectionFailed : .offline
        case NSURLErrorTimedOut:
            return online ? .timeout : .offline
        case NSURLErrorHTTPTooManyRedirects, NSURLErrorRedirectToNonExistentLocation:
            return .tooManyRedirects
        case NSURLErrorUnsupportedURL:
            return .unsupportedScheme
        case NSURLErrorBadURL:
            return .badAddress
        case _ where secureCodes.contains(code):
            return .secureConnection
        default:
            return .other
        }
    }

    /// A load that was stopped on purpose (a new load, a download, a policy decision) is no error.
    static func isCancellation(_ error: NSError) -> Bool {
        if error.domain == NSURLErrorDomain && error.code == NSURLErrorCancelled { return true }
        // WebKitErrorFrameLoadInterruptedByPolicyChange (102) and WebKitErrorPlugInWillHandleLoad (204).
        if error.domain == "WebKitErrorDomain" && (error.code == 102 || error.code == 204) { return true }
        return false
    }
}

/// The words of an error page, in the language of the app. The layout itself comes from the bridge.
enum ErrorPages {
    static func text(kind: ErrorKind, detail: String, offersHttp: Bool) -> MobileErrorText {
        let retry = t("common_try_again")
        let back = t("error_go_back")
        if offersHttp {
            return MobileErrorText(
                title: t("error_no_https_title"), message: t("error_no_https_message"), detail: detail,
                retry: retry, back: back, proceed: t("error_no_https_proceed")
            )
        }
        let words: (String, String)
        switch kind {
        case .offline: words = ("error_offline_title", "error_offline_message")
        case .notFound: words = ("error_not_found_title", "error_not_found_message")
        case .timeout: words = ("error_timeout_title", "error_timeout_message")
        case .connectionFailed: words = ("error_connection_title", "error_connection_message")
        case .secureConnection: words = ("error_certificate_title", "error_certificate_message")
        case .tooManyRedirects: words = ("error_redirects_title", "error_redirects_message")
        case .unsupportedScheme: words = ("error_scheme_title", "error_scheme_message")
        case .badAddress: words = ("error_bad_address_title", "error_bad_address_message")
        case .other: words = ("error_other_title", "error_other_message")
        }
        return MobileErrorText(
            title: t(words.0), message: t(words.1), detail: detail, retry: retry, back: back, proceed: ""
        )
    }
}
