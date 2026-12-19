import Foundation
import PagariKit

/// Alamat dashboard yang disimpan setelah pairing.
struct DashboardEndpoint: Equatable {
    var host: String
    var port: Int

    var isValid: Bool {
        !host.trimmingCharacters(in: .whitespaces).isEmpty && (1...65535).contains(port)
    }
}

enum DashboardError: LocalizedError {
    case badAddress
    case http(Int)
    case pinMismatch
    case badRules

    var errorDescription: String? {
        switch self {
        case .badAddress: "Alamat dashboard tidak valid."
        case let .http(code): "Dashboard menjawab dengan kode \(code)."
        case .pinMismatch: "Sertifikat dashboard berbeda dari yang dipin. Lupakan pairing ini dulu."
        case .badRules: "Aturan dari dashboard tidak bisa dibaca."
        }
    }
}

/// Klien HTTP dashboard: pairing, tarik aturan, kirim status. Tanpa penegakan.
struct DashboardClient {
    let endpoint: DashboardEndpoint
    let pin: String?

    private func url(_ path: String) throws -> URL {
        var text = "https://\(endpoint.host):\(endpoint.port)\(path)"
        if endpoint.host.contains(":") { // IPv6 literal
            text = "https://[\(endpoint.host)]:\(endpoint.port)\(path)"
        }
        guard let url = URL(string: text) else { throw DashboardError.badAddress }
        return url
    }

    private func check(_ response: URLResponse) throws {
        guard let http = response as? HTTPURLResponse else { return }
        guard (200..<300).contains(http.statusCode) else { throw DashboardError.http(http.statusCode) }
    }

    private func send(_ request: URLRequest, pin: String?) async throws -> Data {
        let pinned = PinnedSession(expectedPin: pin)
        do {
            let (data, response) = try await pinned.session.data(for: request)
            try check(response)
            return data
        } catch let error as URLError
            where error.code == .serverCertificateUntrusted || error.code == .cancelled
        {
            throw DashboardError.pinMismatch
        }
    }

    /// Pairing pertama: pin diterima saat itu juga (TOFU) dan dikembalikan untuk disimpan.
    func pair(code: String, deviceName: String) async throws -> (PairingResponse, String?) {
        var request = URLRequest(url: try url("/pair"))
        request.httpMethod = "POST"
        request.timeoutInterval = 10
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try PairingRequest(code: code, deviceName: deviceName).body()
        let pinned = PinnedSession(expectedPin: nil)
        let (data, response) = try await pinned.session.data(for: request)
        try check(response)
        return (PairingResponse.parse(data), pinned.capturedPin)
    }

    func rules(token: String) async throws -> Data {
        let encoded = token.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? token
        var request = URLRequest(url: try url("/rules?token=\(encoded)"))
        request.timeoutInterval = 10
        let data = try await send(request, pin: pin)
        guard RulesSummary.parse(data) != nil else { throw DashboardError.badRules }
        return data
    }

    /// Status minimum B1: tidak ada penegakan, jadi tier "none".
    func pushStatus(token: String) async throws {
        var request = URLRequest(url: try url("/status"))
        request.httpMethod = "POST"
        request.timeoutInterval = 10
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        let body: [String: Any] = [
            "token": token,
            "foreground_package": "org.openparentalguard.agent.ios",
            "timestamp": Int(Date().timeIntervalSince1970),
            "usage_today_ms": 0,
            "weekly_usage": [String: Int](),
            "keyword_alerts": [[String: Any]](),
            "enforcement_tier": "none",
            "accessibility_on": false,
            "paused_packages": [String](),
            "enforcement_failures": [[String: Any]](),
        ]
        request.httpBody = try JSONSerialization.data(withJSONObject: body)
        _ = try await send(request, pin: pin)
    }
}
