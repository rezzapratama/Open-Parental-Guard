import CryptoKit
import Foundation
import Security

/// Sesi HTTPS dengan cert pin (TOFU saat pairing pertama).
/// Pin adalah SHA-256 dari sertifikat daun, format hex.
final class PinnedSession: NSObject, URLSessionDelegate, @unchecked Sendable {
    private let expectedPin: String?
    private let lock = NSLock()
    private var captured: String?

    init(expectedPin: String?) {
        self.expectedPin = expectedPin
        super.init()
    }

    lazy var session: URLSession = .init(configuration: .ephemeral, delegate: self, delegateQueue: nil)

    var capturedPin: String? {
        lock.lock()
        defer { lock.unlock() }
        return captured
    }

    func urlSession(
        _: URLSession,
        didReceive challenge: URLAuthenticationChallenge,
        completionHandler: @escaping @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
    ) {
        guard challenge.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust,
              let trust = challenge.protectionSpace.serverTrust,
              let pin = Self.pin(for: trust)
        else {
            completionHandler(.performDefaultHandling, nil)
            return
        }
        if let expectedPin, pin != expectedPin {
            completionHandler(.cancelAuthenticationChallenge, nil)
            return
        }
        lock.lock()
        captured = pin
        lock.unlock()
        completionHandler(.useCredential, URLCredential(trust: trust))
    }

    /// Hex SHA-256 sertifikat daun, atau null bila rantai tidak ada.
    static func pin(for trust: SecTrust) -> String? {
        guard let chain = SecTrustCopyCertificateChain(trust) as? [SecCertificate],
              let leaf = chain.first
        else { return nil }
        let der = SecCertificateCopyData(leaf) as Data
        return SHA256.hash(data: der).map { String(format: "%02x", $0) }.joined()
    }
}
