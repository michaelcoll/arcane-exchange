import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The form that records a sealed product, or edits a purchase: type, set among the known sets,
/// optional name, price in euros and day of the purchase (today for a new one). A single card
/// purchase only has its amount and its day. An edit also deletes the purchase.
///
/// No `#Preview` here on purpose: the screen loads the sets and the Product references from the
/// API on `.task`, which hangs the Xcode preview agent. `ProductReferenceSections` carries the
/// preview instead.
struct PurchaseFormView: View {
    @State private var model: PurchaseFormViewModel
    @State private var confirmsDeletion = false
    private let onSaved: () -> Void
    private let onDeleted: () -> Void

    @Environment(\.dismiss) private var dismiss

    init(
        api: any APIProtocol,
        editing purchase: Purchase?,
        onSaved: @escaping () -> Void,
        onDeleted: @escaping () -> Void = {}
    ) {
        _model = State(initialValue: PurchaseFormViewModel(api: api, editing: purchase))
        self.onSaved = onSaved
        self.onDeleted = onDeleted
    }

    var body: some View {
        NavigationStack {
            Form {
                if model.editsProduct {
                    Section {
                        NavigationLink {
                            SealedProductSetPicker(choice: model.choice)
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
                    if model.setCode != nil {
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
                if model.isEditing {
                    Section {
                        Button("Supprimer l'achat", role: .destructive) { confirmsDeletion = true }
                            .disabled(model.isSaving)
                    }
                }
            }
            .purchaseDeletionDialog(isPresented: $confirmsDeletion) { delete() }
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
            ProductReferenceSections(
                groups: model.referenceGroups,
                setCode: model.setCode ?? "",
                selectedID: model.selectedReference?.id,
                onSelect: { model.selectedReference = $0 }
            )
            if model.canEnterManually {
                Section {
                    Button("Mon produit n'est pas dans la liste") { model.enterManually() }
                }
            }
        }
    }

    private func delete() {
        Task {
            if await model.delete() {
                onDeleted()
                dismiss()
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

/// The Product references of a set, one section per type: the picker of the form, and of the
/// detail of a purchase.
struct ProductReferenceSections: View {
    let groups: [ProductReferenceGroup]
    let setCode: String
    let selectedID: String?
    let onSelect: (ProductReference) -> Void

    var body: some View {
        ForEach(groups) { group in
            Section(PurchaseCopy.label(for: group.type)) {
                ForEach(group.references, id: \.id) { reference in
                    CheckRow(
                        title: reference.name,
                        isSelected: selectedID == reference.id,
                        accessory: {
                            SealedProductImageView(
                                imagePath: reference.image_url,
                                type: reference.product_type,
                                setCode: setCode
                            )
                        },
                        action: { onSelect(reference) }
                    )
                }
            }
        }
    }
}

#Preview("Références d'un set") {
    Form {
        ProductReferenceSections(
            groups: ProductReferenceGroup.groups(of: ProductReference.previewReferences),
            setCode: "FDN",
            selectedID: "r-collector",
            onSelect: { _ in }
        )
    }
}

/// The sets to pick from, searchable: the picker of the form, and of the detail of a purchase.
struct SealedProductSetPicker: View {
    let choice: ProductReferenceChoice

    @Environment(\.dismiss) private var dismiss
    @State private var query = ""

    var body: some View {
        List(SetSearch.filter(choice.sets, matching: query), id: \.code) { set in
            CheckRow(
                title: set.name,
                isSelected: choice.setCode == set.code,
                accessory: { SetSymbol(setCode: set.code).foregroundStyle(.secondary) },
                action: {
                    choice.setCode = set.code
                    dismiss()
                }
            )
        }
        .overlay {
            if let error = choice.setsError {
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
