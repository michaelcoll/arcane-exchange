import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The detail of a sealed product: what it contained, the value of that content at today's trend
/// prices, its Sealed value, and its profitability against its price.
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
                header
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

    /// The image of the product, its name, and what was paid.
    private var header: some View {
        VStack(spacing: 6) {
            if let type = model.purchase.product_type, let set = model.purchase.set {
                SealedProductImageView(
                    imagePath: model.purchase.image_url,
                    type: type,
                    setCode: set.code,
                    size: 150
                )
            }
            Text(PurchaseCopy.title(of: model.purchase))
                .font(.title3.weight(.semibold))
                .multilineTextAlignment(.center)
            Text(model.paidLabel)
                .font(.footnote.monospacedDigit())
                .foregroundStyle(.secondary)
        }
        .padding(.top, 8)
    }

    /// "Encore scellé", its Sealed value and profitability when it has them, and the scan button.
    private var closedContent: some View {
        VStack(spacing: 16) {
            VStack(alignment: .leading, spacing: 8) {
                Label("Encore scellé", systemImage: "lock.fill")
                    .font(.subheadline.weight(.semibold))
                Text("Ouvre le produit et scanne ses cartes : la rentabilité se calcule au fil du scan.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                if let sealedValue = model.sealedValueLabel {
                    LabeledContent("Valeur du scellé", value: sealedValue)
                }
                if let profitability = model.profitabilityLabel {
                    LabeledContent("Rentabilité", value: profitability)
                    if let basis = model.profitabilityBasisLabel {
                        Text(basis)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
            }
            .padding(14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .tintSecondary(in: RoundedRectangle(cornerRadius: 14, style: .continuous))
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
            sectionHeader(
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
            sectionHeader(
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

    private func sectionHeader(_ title: some View, trailing: String) -> some View {
        HStack {
            title
            Spacer()
            Text(trailing).monospacedDigit()
        }
        .font(.footnote.weight(.semibold))
        .textCase(.uppercase)
        .foregroundStyle(.secondary)
    }
}

#Preview {
    NavigationStack {
        PurchaseDetailView(
            purchase: Purchase(
                amount_cents: 499,
                id: "p-1",
                kind: .sealed_product,
                name: nil,
                product_type: .BOOSTER,
                purchased_on: "2026-11-13",
                set: .init(code: "FDN", name: "Foundations")
            ),
            api: APIClientFactory.preview
        )
    }
    .environment(AppRouter())
}
