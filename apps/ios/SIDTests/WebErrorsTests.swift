import XCTest
@testable import SID

final class WebErrorsTests: XCTestCase {
    func testWithANetworkAFailureSaysWhatFailed() {
        XCTAssertEqual(WebErrors.kind(code: NSURLErrorCannotFindHost, online: true), .notFound)
        XCTAssertEqual(WebErrors.kind(code: NSURLErrorDNSLookupFailed, online: true), .notFound)
        XCTAssertEqual(WebErrors.kind(code: NSURLErrorCannotConnectToHost, online: true), .connectionFailed)
        XCTAssertEqual(WebErrors.kind(code: NSURLErrorNetworkConnectionLost, online: true), .connectionFailed)
        XCTAssertEqual(WebErrors.kind(code: NSURLErrorTimedOut, online: true), .timeout)
    }

    func testWithoutANetworkEveryNetworkFailureIsOffline() {
        for code in [
            NSURLErrorNotConnectedToInternet, NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed,
            NSURLErrorCannotConnectToHost, NSURLErrorNetworkConnectionLost, NSURLErrorTimedOut,
        ] {
            XCTAssertEqual(WebErrors.kind(code: code, online: false), .offline, "code \(code)")
        }
    }

    func testFailuresThatAreNotAboutTheNetworkDoNotDependOnBeingOnline() {
        let expected: [Int: ErrorKind] = [
            NSURLErrorHTTPTooManyRedirects: .tooManyRedirects,
            NSURLErrorUnsupportedURL: .unsupportedScheme,
            NSURLErrorBadURL: .badAddress,
            NSURLErrorServerCertificateUntrusted: .secureConnection,
            NSURLErrorServerCertificateHasBadDate: .secureConnection,
            NSURLErrorServerCertificateHasUnknownRoot: .secureConnection,
            NSURLErrorSecureConnectionFailed: .secureConnection,
        ]
        for (code, kind) in expected {
            XCTAssertEqual(WebErrors.kind(code: code, online: true), kind, "online, code \(code)")
            XCTAssertEqual(WebErrors.kind(code: code, online: false), kind, "offline, code \(code)")
        }
    }

    func testEveryOtherCodeIsOther() {
        for code in [-1, 0, 1, 404, NSURLErrorZeroByteResource, NSURLErrorCannotDecodeContentData] {
            XCTAssertEqual(WebErrors.kind(code: code, online: true), .other, "code \(code)")
        }
    }

    func testAStoppedLoadIsNoError() {
        XCTAssertTrue(WebErrors.isCancellation(NSError(domain: NSURLErrorDomain, code: NSURLErrorCancelled)))
        XCTAssertTrue(WebErrors.isCancellation(NSError(domain: "WebKitErrorDomain", code: 102)))
        XCTAssertFalse(WebErrors.isCancellation(NSError(domain: NSURLErrorDomain, code: NSURLErrorTimedOut)))
        XCTAssertFalse(WebErrors.isCancellation(NSError(domain: "WebKitErrorDomain", code: 101)))
    }

    func testTheErrorPageOffersHttpOnlyWhenAskedTo() {
        let plain = ErrorPages.text(kind: .notFound, detail: "x", offersHttp: false)
        XCTAssertFalse(plain.title.isEmpty)
        XCTAssertFalse(plain.message.isEmpty)
        XCTAssertEqual(plain.proceed, "")
        XCTAssertEqual(plain.detail, "x")
        let secure = ErrorPages.text(kind: .notFound, detail: "", offersHttp: true)
        XCTAssertFalse(secure.proceed.isEmpty)
        XCTAssertNotEqual(secure.title, plain.title)
    }
}
