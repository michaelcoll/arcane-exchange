import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The form that records a sealed product, or edits a purchase: type, set among the known sets,
/// optional name, price in euros and day of the purchase (today for a new one). A single card
/// purchase only has its amount and its day.
struct PurchaseFormView: View {
    @State private var model: PurchaseFormViewModel
    private let onSaved: () -> Void

    @Environment(\.dismiss) private var dismiss

    init(api: any APIProtocol, editing purchase: Purchase?, onSaved: @escaping () -> Void) {
        _model = State(initialValue: PurchaseFormViewModel(api: api, editing: purchase))
        self.onSaved = onSaved
    }

    var body: some View {
        NavigationStack {
            Form {
                if !model.isSingleCard {
                    Section {
                        NavigationLink {
                            SealedProductSetPicker(model: model)
                        } label: {
                            LabeledContent("Set", value: model.selectedSet?.name ?? "Choisir")
                        }
                        if model.isManualEntry {
                            Picker("Type", selection: $model.productType) {
                                ForEach(SealedProductType.allCases, id: \.self) { type in
                                    Text(PurchaseCopy.label(for: type)).tag(type)
                                }
                            }
                            TextField("Nom (facultatif)", text: $model.name)
                        }
                    }
                    if !model.isEditing, model.setCode != nil {
                        productSections
                    }
                }
                Section {
                    LabeledContent(model.isSingleCard ? "Montant" : "Prix") {
                        HStack(spacing: 4) {
                            TextField("0", text: $model.priceText)
                                .keyboardType(.decimalPad)
                                .multilineTextAlignment(.trailing)
                            Text("€").foregroundStyle(.secondary)
                        }
                    }
                    DatePicker("Date", selection: $model.date, in: ...Date(), displayedComponents: .date)
                }
                if let error = model.writeError {
                    Section {
                        Text(error).foregroundStyle(Palette.down)
                    }
                }
            }
            .navigationTitle(model.isEditing ? "Modifier l'achat" : "Nouvel achat")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button("Annuler") { dismiss() }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Enregistrer") { save() }
                        .disabled(!model.canSubmit || model.isSaving)
                }
            }
            .task { await model.loadSets() }
            .task(id: model.setCode) { await model.loadReferences() }
        }
        .presentationDetents([.large])
    }

    /// The products of the chosen set by type, then the way out; once the way out is taken, a way
    /// back to the list when the set has one.
    @ViewBuilder private var productSections: some View {
        if !model.referencesLoaded {
            Section {
                ProgressView().frame(maxWidth: .infinity)
            }
        } else if model.isManualEntry {
            if !model.references.isEmpty {
                Section {
                    Button("Choisir dans la liste") { model.chooseFromList() }
                }
            }
        } else {
            ForEach(model.referenceGroups) { group in
                Section(PurchaseCopy.label(for: group.type)) {
                    ForEach(group.references, id: \.id) { reference in
                        CheckRow(
                            title: reference.name,
                            isSelected: model.selectedReference?.id == reference.id,
                            accessory: {
                                SealedProductPictogramView(type: reference.product_type, setCode: model.setCode ?? "")
                            },
                            action: { model.selectedReference = reference }
                        )
                    }
                }
            }
            Section {
                Button("Mon produit n'est pas dans la liste") { model.enterManually() }
            }
        }
    }

    private func save() {
        Task {
            if await model.submit() {
                onSaved()
                dismiss()
            }
        }
    }
}

private struct SealedProductSetPicker: View {
    let model: PurchaseFormViewModel

    @Environment(\.dismiss) private var dismiss
    @State private var query = ""

    var body: some View {
        List(SetSearch.filter(model.sets, matching: query), id: \.code) { set in
            CheckRow(
                title: set.name,
                isSelected: model.setCode == set.code,
                accessory: { SetSymbol(setCode: set.code).foregroundStyle(.secondary) },
                action: {
                    model.setCode = set.code
                    dismiss()
                }
            )
        }
        .overlay {
            if let error = model.loadError {
                ContentUnavailableView(
                    "Sets indisponibles",
                    systemImage: "exclamationmark.triangle",
                    description: Text(error)
                )
            }
        }
        .searchable(text: $query, prompt: "Rechercher un set")
        .navigationTitle("Set")
        .navigationBarTitleDisplayMode(.inline)
    }
}
