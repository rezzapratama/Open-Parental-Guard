import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

@MainActor
private enum Defaults {
    static var deviceName: String {
        #if canImport(UIKit)
        UIDevice.current.name
        #else
        "Perangkat"
        #endif
    }
}

struct PairingView: View {
    let state: AppState

    @State private var host = ""
    @State private var port = "48219"
    @State private var code = ""
    @State private var deviceName = Defaults.deviceName

    private var portValue: Int? { Int(port) }

    var body: some View {
        Form {
            Section("Dashboard") {
                TextField("Alamat, mis. 192.168.1.5", text: $host)
                    .autocorrectionDisabled()
                TextField("Port", text: $port)
            }
            Section("Pairing") {
                TextField("Kode 6 digit", text: $code)
                TextField("Nama perangkat", text: $deviceName)
            }
            if let message = state.message {
                Section { Text(message).font(.footnote) }
            }
            Section {
                Button {
                    guard let portValue else { return }
                    Task { await state.pair(host: host, port: portValue, code: code, deviceName: deviceName) }
                } label: {
                    if state.busy { ProgressView() } else { Text("Pair") }
                }
                .disabled(state.busy || host.isEmpty || code.isEmpty || portValue == nil)
            } footer: {
                Text("Aplikasi ini belum bisa memblokir aplikasi lain di iOS. Pairing hanya menyinkronkan aturan dan status.")
            }
        }
    }
}
