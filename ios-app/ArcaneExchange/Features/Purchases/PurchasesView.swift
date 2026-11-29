import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The Achats scellés screen, pushed from the Collection tab: the player's sealed products, the
/// closed ones first then the opened ones by month, the creation of a purchase, and the edition
/// and deletion of one. Deleting one never removes a card from the collection.
struct PurchasesView: View {
    private struct EditedPurchase: Identifiable {
        let purchase: Purchase

        var id: String {
            purchase.id
        }
    }

    @Environment(AppRouter.self) private var router
    private let api: any APIProtocol
    @State private var shownPurchase: Purchase?
    @State private var model: PurchasesViewModel
    @State private var isCreating = false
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
                PurchaseCreationView(api: api) {
                    Task { await model.reload() }
                }
            }
            .sheet(item: $editedPurchase) { edited in
                PurchaseFormView(
                    api: api,
                    editing: edited.purchase,
                    onSaved: { Task { await model.reload() } },
                    onDeleted: { Task { await model.reload() } }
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
                            closedRow(purchase)
                        }
                    }
                }
                ForEach(model.months) { month in
                    Section {
                        ForEach(month.purchases, id: \.id) { purchase in
                            NavigationLink {
                                detail(of: purchase)
                            } label: {
                                openedRow(purchase)
                            }
                            .swipeActions(edge: .trailing) { swipeButtons(purchase) }
                        }
                    } header: {
                        monthHeader(month)
                    }
                }
            }
            .navigationDestination(item: $shownPurchase) { detail(of: $0) }
            .refreshableToCompletion { await model.reload() }
        }
    }

    private func detail(of purchase: Purchase) -> some View {
        PurchaseDetailView(purchase: purchase, api: api, onChanged: {
            Task { await model.reload() }
        })
    }

    @ViewBuilder private func image(of purchase: Purchase) -> some View {
        if let type = purchase.product_type, let set = purchase.set {
            SealedProductImageView(imagePath: purchase.image_url, type: type, setCode: set.code)
        } else if let set = PurchaseCopy.set(of: purchase) {
            SetSymbol(setCode: set.code)
                .foregroundStyle(.secondary)
        }
    }

    @ViewBuilder private func swipeButtons(_ purchase: Purchase) -> some View {
        Button("Supprimer", systemImage: "trash", role: .destructive) { purchaseToDelete = purchase }
        Button("Modifier", systemImage: "pencil") { editedPurchase = EditedPurchase(purchase: purchase) }
            .tint(Palette.primary)
    }

    /// The "Encore scellé" card: the price paid, the profitability on the Sealed value when there
    /// is one, a button to the detail and "Ouvrir", which scans with this product chosen.
    private func closedRow(_ purchase: Purchase) -> some View {
        HStack(spacing: 12) {
            image(of: purchase)
            VStack(alignment: .leading, spacing: 2) {
                Text(PurchaseCopy.title(of: purchase))
                    .font(.subheadline.weight(.semibold))
                HStack(spacing: 6) {
                    Text("Encore scellé · \(Price.euros(cents: Int(purchase.amount_cents)))")
                    if let percent = purchase.profitability_percent {
                        Text(PurchaseCopy.signedPercent(percent))
                            .foregroundStyle(gainColor(percent))
                    }
                }
                .font(.caption)
                .foregroundStyle(.secondary)
            }
            Spacer()
            Button("Voir \(PurchaseCopy.title(of: purchase))", systemImage: "chevron.right") {
                shownPurchase = purchase
            }
            .labelStyle(.iconOnly)
            .buttonStyle(.borderless)
            Button("Ouvrir", systemImage: "viewfinder") { router.scan(sealedProductID: purchase.id) }
        }
        .swipeActions(edge: .trailing) { swipeButtons(purchase) }
    }

    private func monthHeader(_ month: PurchaseMonth) -> some View {
        HStack {
            Text(month.title)
            Spacer()
            Text(PurchaseCopy.signedEuros(cents: month.netCents))
                .foregroundStyle(gainColor(Double(month.netCents)))
        }
    }

    private func gainColor(_ value: Double) -> Color {
        value < 0 ? Palette.down : .green
    }

    private func openedRow(_ purchase: Purchase) -> some View {
        HStack(spacing: 12) {
            image(of: purchase)
            VStack(alignment: .leading, spacing: 2) {
                Text(PurchaseCopy.title(of: purchase))
                Text(PurchaseCopy.openedSubtitle(of: purchase))
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            if let percent = purchase.profitability_percent {
                Text(PurchaseCopy.signedPercent(percent))
                    .font(.caption.weight(.semibold).monospacedDigit())
                    .foregroundStyle(gainColor(percent))
            }
        }
    }
}
