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
        List {
            if let type = model.purchase.product_type, let set = model.purchase.set {
                Section {
                    SealedProductImageView(
                        imagePath: model.purchase.image_url,
                        type: type,
                        setCode: set.code,
                        size: 96
                    )
                    .frame(maxWidth: .infinity)
                }
                .listRowBackground(Color.clear)
            }
            Section {
                LabeledContent("Prix", value: Price.euros(cents: Int(model.purchase.amount_cents)))
                if let sealedValue = model.sealedValueLabel {
                    LabeledContent("Valeur du scellé", value: sealedValue)
                }
                if let value = model.valueLabel {
                    LabeledContent("Valeur du contenu", value: value)
                }
                if let profitability = model.profitabilityLabel {
                    LabeledContent("Rentabilité", value: profitability)
                }
            } header: {
                Text(PurchaseCopy.subtitle(of: model.purchase))
            } footer: {
                VStack(alignment: .leading) {
                    if let basis = model.profitabilityBasisLabel {
                        Text(basis)
                    }
                    if let withoutTrend = model.withoutTrendLabel {
                        Text(withoutTrend)
                    }
                }
            }
            if let action = model.linkActionLabel {
                Section {
                    Button(action) {
                        model.startLinking()
                        isPickingReference = true
                    }
                }
            }
            if let action = model.scanActionLabel {
                Section {
                    Button(action) { router.scan(sealedProductID: model.purchase.id) }
                }
            }
            if let detail = model.detail {
                Section("Contenu") {
                    if detail.content.isEmpty {
                        Text("Aucune carte rattachée pour l'instant.")
                            .foregroundStyle(.secondary)
                    }
                    ForEach(detail.content, id: \.self) { line in
                        row(line)
                    }
                }
            }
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

    private func row(_ line: PurchaseContentLine) -> some View {
        HStack(spacing: 12) {
            CardImageView(url: CardArtwork.url(imagePath: line.image_url), foil: line.foil)
                .frame(width: 40, height: 56)
                .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))
            VStack(alignment: .leading, spacing: 2) {
                Text(line.name)
                    .lineLimit(1)
                Text("\(line.set_code) · \(line.collector_number) · \(line.language_code)\(line.foil ? " · Foil" : "")")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            VStack(alignment: .trailing, spacing: 2) {
                Text("×\(line.quantity)")
                    .font(.body.monospacedDigit())
                Text(Price.eurosOrDash(cents: line.trend_cents.map(Int.init)))
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(.secondary)
            }
        }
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
