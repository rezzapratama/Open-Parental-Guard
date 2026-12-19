import Foundation
import Observation
import PagariKit
import PolicyCore

/// Keadaan aplikasi: pairing tersimpan, aturan terakhir, dan pesan status.
@MainActor
@Observable
final class AppState {
    private let store = KeychainStore()
    private let defaults = UserDefaults.standard

    var endpoint: DashboardEndpoint?
    var token: String?
    var pin: String?
    var summary: RulesSummary?
    var policy: PolicyBridge?
    var message: String?
    var busy = false

    init() {
        let host = defaults.string(forKey: "dashboardHost")
        let port = defaults.integer(forKey: "dashboardPort")
        if let host, port > 0 {
            endpoint = DashboardEndpoint(host: host, port: port)
        }
        token = store.read(account: "token")
        pin = store.read(account: "certPin")
    }

    var isPaired: Bool { token != nil && endpoint != nil }

    private var client: DashboardClient? {
        guard let endpoint else { return nil }
        return DashboardClient(endpoint: endpoint, pin: pin)
    }

    func pair(host: String, port: Int, code: String, deviceName: String) async {
        let cleanHost = host.trimmingCharacters(in: .whitespacesAndNewlines)
        let target = DashboardEndpoint(host: cleanHost, port: port)
        guard target.isValid, !code.isEmpty else {
            message = "Isi alamat, port, dan kode pairing."
            return
        }
        busy = true
        defer { busy = false }
        do {
            let (response, capturedPin) = try await DashboardClient(endpoint: target, pin: nil)
                .pair(code: code.trimmingCharacters(in: .whitespaces), deviceName: deviceName)
            guard response.success, let newToken = response.token else {
                message = response.status == "invalid_code"
                    ? "Kode pairing salah."
                    : "Pairing gagal: \(response.status)."
                return
            }
            token = newToken
            pin = capturedPin
            endpoint = target
            store.save(newToken, account: "token")
            if let capturedPin { store.save(capturedPin, account: "certPin") }
            defaults.set(target.host, forKey: "dashboardHost")
            defaults.set(target.port, forKey: "dashboardPort")
            message = "Pairing berhasil."
            await refresh()
        } catch {
            message = error.localizedDescription
        }
    }

    func refresh() async {
        guard let client, let token else { return }
        busy = true
        defer { busy = false }
        do {
            let data = try await client.rules(token: token)
            summary = RulesSummary.parse(data)
            let engine = PolicyBridge()
            try engine.load(rulesJSON: String(decoding: data, as: UTF8.self))
            policy = engine
            try? await client.pushStatus(token: token)
            message = "Aturan diperbarui."
        } catch {
            message = error.localizedDescription
        }
    }

    /// Keputusan domain dari inti Rust yang sama dengan Android dan dashboard.
    func checkDomain(_ text: String) -> DomainDecision? {
        guard !text.trimmingCharacters(in: .whitespaces).isEmpty else { return nil }
        return policy?.checkDomain(text)
    }

    func unpair() {
        token = nil
        pin = nil
        summary = nil
        policy = nil
        endpoint = nil
        store.delete(account: "token")
        store.delete(account: "certPin")
        defaults.removeObject(forKey: "dashboardHost")
        defaults.removeObject(forKey: "dashboardPort")
        message = "Pairing dihapus di perangkat ini. Dashboard masih menyimpan perangkat sampai dilepas di sana."
    }
}
