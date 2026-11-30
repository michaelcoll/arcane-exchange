import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The Achats scellés screen, pushed from the Collection tab: the player's sealed products, the
/// closed ones first then the opened ones by month, the creation of a purchase, and the edition
/// and deletion of one. Deleting one never removes a card from the collection.
///
/// No `#Preview` here on purpose: the screen hits the API on `.task`, which hangs the Xcode
/// preview agent. The pieces it composes (`PurchaseClosedRow`, `PurchaseOpenedRow`,
/// `PurchaseMonthHeader`) carry the previews instead.
struct PurchasesView: View {
    private struct EditedPurchase: Identifiable {
        let purchase: Purchase

        var id: String {
            purchase.id
        }
    }

    private let api: any APIProtocol
    @State private var model: PurchasesViewModel
    @State private var isCreating = false
    @State private var createdPurchase: Purchase?
    @State private var editedPurchase: EditedPurchase?
    @State private var purchaseToDelete: Purchase?

    init(api: any APIProtocol) {
        self.api = api
        _model = State(initialValue: PurchasesViewModel(api: api))
    }

    var body: some View {
        // No stack of its own: the screen is pushed on the one of the Collection tab.
        content
            .navigationTitle("Achats scellés")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Nouvel achat", systemImage: "plus") { isCreating = true }
                        .disabled(model.isWriting)
                }
            }
            .task { await model.reload() }
            .reloadAfterScan { await model.reload() }
            .fullScreenCover(isPresented: $isCreating) {
                PurchaseCreationView(api: api) { outcome in
                    Task { await model.reload() }
                    if case let .created(created) = outcome {
                        createdPurchase = created
                    }
                }
            }
            .navigationDestination(item: $createdPurchase) { purchase in
                detail(of: purchase)
            }
            .fullScreenCover(item: $editedPurchase) { edited in
                PurchaseCreationView(
                    api: api,
                    editing: edited.purchase,
                    onDone: { _ in Task { await model.reload() } }
                )
            }
            .purchaseDeletionDialog(presenting: $purchaseToDelete) { purchase in
                Task { await model.delete(purchase) }
            }
            .alert(
                "Suppression impossible",
                isPresented: Binding(
                    get: { model.writeError != nil },
                    set: {
                        if !$0 {
                            model.writeError = nil
                        }
                    }
                ),
                presenting: model.writeError,
                actions: { _ in Button("OK", role: .cancel) {} },
                message: { Text($0) }
            )
    }

    @ViewBuilder private var content: some View {
        switch model.paginator.phase {
        case .firstLoad:
            ProgressView()
                .controlSize(.large)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        case let .failed(message):
            ContentUnavailableView {
                Label("Achats indisponibles", systemImage: "exclamationmark.triangle")
            } description: {
                Text(message)
            } actions: {
                Button("Réessayer") { Task { await model.reload() } }
            }
        case .empty:
            ContentUnavailableView(
                "Aucun achat",
                systemImage: "shippingbox",
                description: Text("Enregistre un booster, une display ou un deck pour suivre ce que tu dépenses.")
            )
        case .content:
            List {
                if !model.closedProducts.isEmpty {
                    Section {
                        ForEach(model.closedProducts, id: \.id) { purchase in
                            NavigationLink {
                                detail(of: purchase)
                            } label: {
                                PurchaseClosedRow(purchase: purchase)
                            }
                            .swipeActions(edge: .trailing) { swipeButtons(purchase) }
                        }
                    }
                }
                ForEach(model.months) { month in
                    Section {
                        ForEach(month.purchases, id: \.id) { purchase in
                            NavigationLink {
                                detail(of: purchase)
                            } label: {
                                PurchaseOpenedRow(purchase: purchase)
                            }
                            .swipeActions(edge: .trailing) { swipeButtons(purchase) }
                        }
                    } header: {
                        PurchaseMonthHeader(title: month.title, netCents: month.netCents)
                    }
                }
            }
            .refreshableToCompletion { await model.reload() }
        }
    }

    private func detail(of purchase: Purchase) -> some View {
        PurchaseDetailView(purchase: purchase, api: api, onChanged: {
            Task { await model.reload() }
        })
    }

    @ViewBuilder private func swipeButtons(_ purchase: Purchase) -> some View {
        Button("Supprimer", systemImage: "trash", role: .destructive) { purchaseToDelete = purchase }
        Button("Modifier", systemImage: "pencil") { editedPurchase = EditedPurchase(purchase: purchase) }
            .tint(Palette.primary)
    }
}
