import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The full-screen creation of a sealed product purchase, in steps: the set, the type among five
/// tiles, the Product reference of that type (or the typed-in entry), then the price and the day.
/// It ends on "Créer et scanner" or "Créer sans ouvrir".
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
                    typeTiles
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
                chosenProduct
            }
        }
    }

    private var typeTiles: some View {
        LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 12) {
            ForEach(SealedProductType.allCases, id: \.self) { type in
                Button {
                    model.chooseType(type)
                } label: {
                    VStack(spacing: 6) {
                        SealedProductPictogramView(type: type, setCode: model.setCode ?? "", size: 56)
                        Text(PurchaseCopy.label(for: type))
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.primary)
                        Text(PurchaseCopy.references(model.referenceCount(of: type)))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 10)
                    .background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.vertical, 4)
    }

    private func changeTypeHeader(title: String) -> some View {
        HStack {
            Text(title)
            Spacer()
            Button("Changer de type") { model.changeType() }
                .textCase(nil)
        }
    }

    @ViewBuilder private var chosenProduct: some View {
        if let reference = model.selectedReference {
            HStack(spacing: 12) {
                image(of: reference)
                Text(reference.name)
                Spacer(minLength: 8)
                Button("Modifier") { model.changeProduct() }
            }
        } else if let type = model.selectedType {
            HStack(spacing: 12) {
                SealedProductPictogramView(type: type, setCode: model.setCode ?? "")
                Text(PurchaseCopy.label(for: type))
                Spacer(minLength: 8)
                Button("Modifier") { model.changeProduct() }
            }
            TextField("Nom (facultatif)", text: $model.name)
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
