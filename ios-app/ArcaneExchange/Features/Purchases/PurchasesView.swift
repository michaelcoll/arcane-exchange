import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The route of the Achats scellés screen on the Collection tab's stack.
struct PurchasesRoute: Hashable {}

/// The Achats scellés screen, pushed from the Collection tab: the player's sealed products, the
/// closed ones first then the opened ones by month, the creation of a purchase, and the edition
/// and deletion of one. Deleting one never removes a card from the collection.
///
/// Every screen of the chain goes through the stack's `path`: a screen pushed by a
/// `NavigationLink` with a destination sits above the path, so a card opened from a product's
/// content would land under this screen.
///
/// No `#Preview` here on purpose: the screen hits the API on `.task`, which hangs the Xcode
/// preview agent. The pieces it composes (`PurchaseClosedRow`, `PurchaseOpenedRow`,
/// `PurchaseMonthHeader`) carry the previews instead.
struct PurchasesView: View {
    /// A purchase opened from this list. Not `Purchase` itself, whose destination (the card's
    /// "Ouverte dans" section) does not reload this list after an edit.
    private struct DetailRoute: Hashable {
        let purchase: Purchase
    }

    private struct EditedPurchase: Identifiable {
        let purchase: Purchase

        var id: String {
            purchase.id
        }
    }

    private let api: any APIProtocol
    /// The path of the stack this screen is pushed on: the purchase just created opens without a tap.
    @Binding private var path: NavigationPath
    @State private var model: PurchasesViewModel
    @State private var isCreating = false
    @State private var editedPurchase: EditedPurchase?
    @State private var purchaseToDelete: Purchase?

    init(api: any APIProtocol, path: Binding<NavigationPath>) {
        self.api = api
        _path = path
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
                        path.append(DetailRoute(purchase: created))
                    }
                }
            }
            .navigationDestination(for: DetailRoute.self) { detail(of: $0.purchase) }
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
                            NavigationLink(value: DetailRoute(purchase: purchase)) {
                                PurchaseClosedRow(purchase: purchase)
                            }
                            .swipeActions(edge: .trailing) { swipeButtons(purchase) }
                        }
                    }
                }
                ForEach(model.months) { month in
                    Section {
                        ForEach(month.purchases, id: \.id) { purchase in
                            NavigationLink(value: DetailRoute(purchase: purchase)) {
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
