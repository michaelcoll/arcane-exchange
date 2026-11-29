import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The full-screen creation of a sealed product purchase, in steps: the set, the type among five
/// tiles, the Product reference of that type (or the typed-in entry), then the price and the day.
/// It ends on "Créer et scanner" or "Créer sans ouvrir".
///
/// No `#Preview` here on purpose: the screen loads the sets and the Product references from the
/// API on `.task`, which hangs the Xcode preview agent. The pieces it composes
/// (`PurchaseTypeTiles`, `PurchaseChosenProduct`) carry the previews instead.
struct PurchaseCreationView: View {
    @State private var model: PurchaseFormViewModel
    private let onSaved: () -> Void

    @Environment(\.dismiss) private var dismiss
    @Environment(AppRouter.self) private var router

    init(api: any APIProtocol, onSaved: @escaping () -> Void) {
        _model = State(initialValue: PurchaseFormViewModel(api: api))
        self.onSaved = onSaved
    }

    var body: some View {
        NavigationStack {
            Form {
                Section("Set") {
                    NavigationLink {
                        SealedProductSetPicker(choice: model.choice)
                    } label: {
                        LabeledContent("Set", value: model.selectedSet?.name ?? "Choisir")
                    }
                }
                productSections
                Section("Achat") {
                    LabeledContent("Prix payé") {
                        HStack(spacing: 4) {
                            TextField("0", text: $model.priceText)
                                .keyboardType(.decimalPad)
                                .multilineTextAlignment(.trailing)
                            Text("€").foregroundStyle(.secondary)
                        }
                    }
                    DatePicker("Date d'achat", selection: $model.date, in: ...Date(), displayedComponents: .date)
                }
                .disabled(model.step != .purchase)
                .opacity(model.step == .purchase ? 1 : 0.45)
                if let error = model.writeError {
                    Section {
                        Text(error).foregroundStyle(Palette.down)
                    }
                }
            }
            .navigationTitle("Nouvel achat")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button("Annuler") { dismiss() }
                }
            }
            .safeAreaInset(edge: .bottom) { actions }
            .task { await model.loadSets() }
            .task(id: model.setCode) { await model.loadReferences() }
        }
    }

    @ViewBuilder private var productSections: some View {
        switch model.step {
        case .set:
            EmptyView()
        case .type:
            if model.referencesLoaded {
                Section("Produit · type") {
                    PurchaseTypeTiles(
                        setCode: model.setCode ?? "",
                        referenceCount: { model.referenceCount(of: $0) },
                        onChoose: { model.chooseType($0) }
                    )
                }
            } else {
                Section("Produit · type") {
                    ProgressView().frame(maxWidth: .infinity)
                }
            }
        case .product:
            Section {
                ForEach(model.referencesOfSelectedType, id: \.id) { reference in
                    CheckRow(
                        title: reference.name,
                        isSelected: false,
                        accessory: { image(of: reference) },
                        action: { model.selectedReference = reference }
                    )
                }
                Button("Mon produit n'est pas dans la liste") { model.enterManually() }
            } header: {
                changeTypeHeader(title: "Produit · \(PurchaseCopy.label(for: model.selectedType ?? .BOOSTER))")
            }
        case .purchase:
            Section("Produit") {
                PurchaseChosenProduct(
                    reference: model.selectedReference,
                    type: model.selectedType,
                    setCode: model.setCode ?? "",
                    name: $model.name,
                    onChange: { model.changeProduct() }
                )
            }
        }
    }

    private func changeTypeHeader(title: String) -> some View {
        HStack {
            Text(title)
            Spacer()
            Button("Changer de type") { model.changeType() }
                .textCase(nil)
        }
    }

    private func image(of reference: ProductReference) -> some View {
        SealedProductImageView(
            imagePath: reference.image_url,
            type: reference.product_type,
            setCode: model.setCode ?? ""
        )
    }

    private var actions: some View {
        VStack(spacing: 8) {
            Button {
                create(andScan: true)
            } label: {
                Label("Créer et scanner", systemImage: "viewfinder")
                    .frame(maxWidth: .infinity)
            }
            Button("Créer sans ouvrir") { create(andScan: false) }
        }
        .disabled(!model.canSubmit || model.isSaving)
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .background(.bar)
    }

    private func create(andScan: Bool) {
        Task {
            let created = andScan ? await model.createAndScan(router: router) : await model.submit()
            if created {
                onSaved()
                dismiss()
            }
        }
    }
}
