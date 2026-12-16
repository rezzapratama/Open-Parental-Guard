import SwiftUI

struct ContentView: View {
    @State private var state = AppState()

    var body: some View {
        NavigationStack {
            Group {
                if state.isPaired {
                    HomeView(state: state)
                } else {
                    PairingView(state: state)
                }
            }
            .navigationTitle("Pagari")
        }
    }
}
