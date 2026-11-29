import ArcaneExchangeCore
import SwiftUI

extension View {
    /// Runs `reload` when the player comes back from the Scanner tab: the navigation stack keeps
    /// the screen alive behind it, and the batch validated there changed what it shows.
    func reloadAfterScan(_ reload: @escaping () async -> Void) -> some View {
        modifier(ReloadAfterScan(reload: reload))
    }
}

private struct ReloadAfterScan: ViewModifier {
    @Environment(AppRouter.self) private var router
    let reload: () async -> Void

    func body(content: Content) -> some View {
        content.onChange(of: router.tab) { previous, _ in
            if previous == .scanner {
                Task { await reload() }
            }
        }
    }
}
