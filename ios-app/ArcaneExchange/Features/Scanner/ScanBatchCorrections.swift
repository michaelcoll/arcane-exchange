import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The corrections of a scan batch line: its language and its finish.
/// Opened by a tap on its label, the line itself.
struct ScanLineMenu<Label: View>: View {
    let line: ScanBatchLine
    let scanner: ScannerViewModel
    @ViewBuilder let label: Label

    var body: some View {
        Menu {
            Picker("Langue", selection: Binding(
                get: { line.language },
                set: { scanner.setLanguage($0, ofLine: line.id) }
            )) {
                ForEach(CardLanguage.allCases) { language in
                    Text(language.label).tag(language)
                }
            }
            Toggle("Foil", isOn: Binding(
                get: { line.foil },
                set: { scanner.setFoil($0, ofLine: line.id) }
            ))
        } label: {
            label
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
        }
        // The line keeps its own colours, not the accent of a button.
        .tint(.primary)
        .foregroundStyle(.primary)
        .accessibilityHint("Corriger la langue ou le foil")
    }
}
