import ArcaneExchangeCore
import SwiftUI

/// Sheet "Binders" of the My Collection filter menu: the player's binders under their current
/// name, then "Sans binder". None picked means no restriction.
struct BindersSheet: View {
    @Binding var selection: Set<String>
    let binders: [Binder]

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                Section {
                    ForEach(binders, id: \.id) { binder in
                        row(binder.name, id: binder.id)
                    }
                    row("Sans binder", id: CollectionFilters.noBinder)
                }
            }
            .navigationTitle("Binders")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    ResetButton { selection = [] }
                        .disabled(selection.isEmpty)
                }
                ToolbarItem(placement: .topBarTrailing) {
                    CloseButton { dismiss() }
                }
            }
        }
        .presentationDetents([.large])
    }

    private func row(_ title: String, id: String) -> some View {
        CheckRow(title: title, isSelected: selection.contains(id)) { toggle(id) }
    }

    private func toggle(_ id: String) {
        if selection.contains(id) {
            selection.remove(id)
        } else {
            selection.insert(id)
        }
    }
}

#Preview {
    BindersSheet(
        selection: .constant(["none"]),
        binders: [
            Binder(copies: 12, id: "1", is_open: false, name: "Bulk"),
            Binder(copies: 4, id: "2", is_open: true, name: "Trade")
        ]
    )
}
