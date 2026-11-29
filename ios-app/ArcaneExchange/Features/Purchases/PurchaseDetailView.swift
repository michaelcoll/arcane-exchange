import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The detail of a sealed product: what it contained, the value of that content at today's trend
/// prices, its Sealed value, and its profitability against its price.
///
/// No `#Preview` here on purpose: the screen loads the detail from the API on `.task`, which
/// hangs the Xcode preview agent. The pieces it composes (`PurchaseDetailHeader`,
/// `PurchaseClosedBanner`, `PurchaseSectionHeader`, `PurchaseContentGrid`,
/// `PurchaseRecoveredRing`) carry the previews instead.
struct PurchaseDetailView: View {
    @Environment(AppRouter.self) private var router
    @State private var model: PurchaseDetailViewModel
    @State private var isEditing = false
    @Environment(\.dismiss) private var dismiss
    private let api: any APIProtocol
    private let onChanged: () -> Void

    /// `onChanged` is called once the purchase was edited or deleted, so the list reloads.
    init(purchase: Purchase, api: any APIProtocol, onChanged: @escaping () -> Void = {}) {
        self.api = api
        _model = State(initialValue: PurchaseDetailViewModel(purchase: purchase, api: api))
        self.onChanged = onChanged
    }

    var body: some View {
        ScrollView {
            VStack(spacing: 20) {
                PurchaseDetailHeader(purchase: model.purchase, paidLabel: model.paidLabel)
                if model.hasLoaded {
                    if model.isOpened {
                        openedContent
                    } else if model.purchase.kind == .sealed_product {
                        closedContent
                    }
                }
            }
            .padding(.horizontal, 16)
            .padding(.bottom, 24)
        }
        .overlay {
            if let message = model.loadError {
                ContentUnavailableView {
                    Label("Achat indisponible", systemImage: "exclamationmark.triangle")
                } description: {
                    Text(message)
                } actions: {
                    Button("Réessayer") { Task { await model.load() } }
                }
            } else if !model.hasLoaded {
                ProgressView()
                    .controlSize(.large)
            }
        }
        .navigationTitle(PurchaseCopy.title(of: model.purchase))
        .navigationBarTitleDisplayMode(.inline)
        .task { await model.load() }
        .reloadAfterScan { await model.load() }
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button("Modifier l'achat", systemImage: "slider.horizontal.3") { isEditing = true }
            }
        }
        .sheet(isPresented: $isEditing) {
            PurchaseFormView(
                api: api,
                editing: model.purchase,
                onSaved: {
                    Task { await model.load() }
                    onChanged()
                },
                onDeleted: {
                    onChanged()
                    dismiss()
                }
            )
        }
        .refreshableToCompletion { await model.load() }
    }

    /// "Encore scellé", its Sealed value and profitability when it has them, and the scan button.
    private var closedContent: some View {
        VStack(spacing: 16) {
            PurchaseClosedBanner(
                sealedValue: model.sealedValueLabel,
                profitability: model.profitabilityLabel,
                profitabilityBasis: model.profitabilityBasisLabel
            )
            scanButton
        }
    }

    @ViewBuilder private var recoveredRing: some View {
        let percent = model.recoveredPercentLabel
        let gain = model.recoveredGainLabel
        if let ratio = model.recoveredRatio, let percent, let gain {
            PurchaseRecoveredRing(ratio: ratio, percentLabel: percent, gainLabel: gain)
                .frame(maxWidth: .infinity)
        }
    }

    /// The ring, the scan button, then the cards in two sections.
    private var openedContent: some View {
        VStack(alignment: .leading, spacing: 14) {
            recoveredRing
            if let withoutTrend = model.withoutTrendLabel {
                Text(withoutTrend)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity)
            }
            scanButton
                .frame(maxWidth: .infinity)
            PurchaseSectionHeader(
                Label("À protéger · \(model.protectedQuantity)", systemImage: "shield"),
                trailing: model.protectedValueLabel
            )
            if model.protectedLines.isEmpty {
                Text("Aucune carte à 1 € ou plus dans ce produit.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            } else {
                PurchaseContentGrid(lines: model.protectedLines)
            }
            PurchaseSectionHeader(
                Label("Le reste · \(model.restQuantity)", systemImage: "square.stack"),
                trailing: "moins de 1 €"
            )
            .padding(.top, 8)
            PurchaseContentGrid(lines: model.visibleRestLines)
            if let more = model.showMoreLabel {
                Button(more) { model.showMoreRestLines() }
                    .frame(maxWidth: .infinity)
            }
        }
    }

    @ViewBuilder private var scanButton: some View {
        if let action = model.scanActionLabel {
            Button {
                router.scan(sealedProductID: model.purchase.id)
            } label: {
                Label(action, systemImage: "viewfinder")
            }
        }
    }
}
