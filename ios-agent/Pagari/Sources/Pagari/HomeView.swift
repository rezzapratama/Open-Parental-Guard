import SwiftUI

struct HomeView: View {
    let state: AppState

    var body: some View {
        Form {
            if let endpoint = state.endpoint {
                Section("Dashboard") {
                    LabeledContent("Alamat", value: "\(endpoint.host):\(endpoint.port)")
                }
            }
            Section("Aturan dari dashboard") {
                if let summary = state.summary {
                    row("Aplikasi diblokir", summary.blockedPackages)
                    row("Domain diblokir", summary.blockedDomains)
                    row("Kata kunci", summary.keywords)
                    row("Batas waktu", summary.timeLimits)
                    row("Jadwal downtime", summary.downtimeWindows)
                    row("Zona", summary.zones)
                    if !summary.capabilitiesOn.isEmpty {
                        LabeledContent("Fitur aktif", value: summary.capabilitiesOn.joined(separator: ", "))
                    }
                } else {
                    Text("Belum ada aturan yang ditarik.").font(.footnote)
                }
            }
            if let message = state.message {
                Section { Text(message).font(.footnote) }
            }
            Section {
                Button("Tarik ulang aturan") { Task { await state.refresh() } }
                    .disabled(state.busy)
                Button("Hapus pairing di perangkat ini", role: .destructive) { state.unpair() }
            } footer: {
                Text("iOS tidak memberi Pagari izin memblokir aplikasi lain tanpa entitlement Family Controls dari Apple.")
            }
        }
        .task { await state.refresh() }
        .refreshable { await state.refresh() }
    }

    private func row(_ title: String, _ value: Int) -> some View {
        LabeledContent(title, value: "\(value)")
    }
}
