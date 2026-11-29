import ArcaneExchangeCore
import SwiftUI

extension View {
    /// The confirmation to delete a purchase, the same from the list and from the form. The
    /// confirmed item is handed to `onConfirm`: the binding is already cleared when it runs.
    func purchaseDeletionDialog<Item>(
        presenting item: Binding<Item?>,
        onConfirm: @escaping (Item) -> Void
    ) -> some View {
        confirmationDialog(
            "Supprimer cet achat ?",
            isPresented: Binding(get: { item.wrappedValue != nil }, set: {
                if !$0 {
                    item.wrappedValue = nil
                }
            }),
            titleVisibility: .visible,
            presenting: item.wrappedValue
        ) { value in
            Button("Supprimer l'achat", role: .destructive) { onConfirm(value) }
            Button("Annuler", role: .cancel) {}
        } message: { _ in
            Text("Les cartes de ta collection ne sont pas retirées.")
        }
    }

    func purchaseDeletionDialog(isPresented: Binding<Bool>, onConfirm: @escaping () -> Void) -> some View {
        purchaseDeletionDialog(
            presenting: Binding<Bool?>(
                get: { isPresented.wrappedValue ? true : nil },
                set: { isPresented.wrappedValue = $0 != nil }
            ),
            onConfirm: { _ in onConfirm() }
        )
    }
}
