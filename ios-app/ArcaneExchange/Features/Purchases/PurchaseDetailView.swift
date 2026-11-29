import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The detail of a sealed product: what it contained, the value of that content at today's trend
/// prices, its Sealed value, and its profitability against its price.
struct PurchaseDetailView: View {
    @Environment(AppRouter.self) private var router
    @State private var model: PurchaseDetailViewModel
    @State private var isPickingReference = false
    private let onLinked: () -> Void

    init(purchase: Purchase, api: any APIProtocol, onLinked: @escaping () -> Void = {}) {
        _model = State(initialValue: PurchaseDetailViewModel(purchase: purchase, api: api))
        self.onLinked = onLinked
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
                if let action = model.linkActionLabel {
                    Button(action) {
                        model.startLinking()
                        isPickingReference = true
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
        .sheet(isPresented: $isPickingReference) { referencePicker }
        .refreshableToCompletion { await model.load() }
    }

    private var referencePicker: some View {
        NavigationStack {
            List {
                Section {
                    NavigationLink {
                        SealedProductSetPicker(choice: model.choice)
                    } label: {
                        LabeledContent("Set", value: pickedSetName)
                    }
                }
                if let error = model.pickerError {
                    Section {
                        Text(error).foregroundStyle(Palette.down)
                    }
                }
                if !model.choice.referencesLoaded {
                    Section {
                        ProgressView().frame(maxWidth: .infinity)
                    }
                } else {
                    ProductReferenceSections(
                        groups: model.choice.referenceGroups,
                        setCode: model.choice.setCode ?? "",
                        selectedID: model.choice.selectedReference?.id,
                        onSelect: { model.choice.selectedReference = $0 }
                    )
                }
            }
            .navigationTitle(model.linkActionLabel ?? "")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button("Annuler") { isPickingReference = false }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Enregistrer") {
                        Task {
                            if await model.linkSelectedReference() {
                                isPickingReference = false
                                onLinked()
                            }
                        }
                    }
                    .disabled(model.choice.selectedReference == nil || model.isLinking)
                }
            }
            .task { await model.choice.loadSets() }
            .task(id: model.choice.setCode) { await model.choice.loadReferences() }
        }
        .presentationDetents([.large])
    }

    private var pickedSetName: String {
        model.choice.sets.first { $0.code == model.choice.setCode }?.name
            ?? model.purchase.set?.name ?? "Choisir"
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

    /// The ring, the scan button, then the cards in two sections.
    private var openedContent: some View {
        VStack(alignment: .leading, spacing: 14) {
            if let ratio = model.recoveredRatio, let percent = model.recoveredPercentLabel,
               let gain = model.recoveredGainLabel
            {
                PurchaseRecoveredRing(ratio: ratio, percentLabel: percent, gainLabel: gain)
                    .frame(maxWidth: .infinity)
            }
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
