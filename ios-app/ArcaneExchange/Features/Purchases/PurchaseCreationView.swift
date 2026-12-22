import APIClient
import ArcaneExchangeCore
import SwiftUI

/// How the purchase form ended.
enum PurchaseFormOutcome {
    case created(Purchase)
    case saved
    case deleted
}

/// The full-screen creation of a sealed product purchase, in steps: the set, the type among the
/// tiles of the types the set has references for (skipped when it has a single one), the Product
/// reference of that type (or the typed-in entry), then the price and the day.
/// It ends on the ✓ of the bar, which hands the created purchase back to the caller. Given a
/// purchase, it edits it instead, starting on its own product, with a last row to delete it.
///
/// No `#Preview` here on purpose: the screen loads the sets and the Product references from the
/// API on `.task`, which hangs the Xcode preview agent. The pieces it composes
/// (`PurchaseTypeTiles`, `PurchaseChosenProduct`) carry the previews instead.
struct PurchaseCreationView: View {
    @State private var model: PurchaseFormViewModel
    @State private var confirmsDeletion = false
    private let onDone: (PurchaseFormOutcome) -> Void

    @Environment(\.dismiss) private var dismiss

    /// `onDone` is called with how the form ended, before it closes.
    init(
        api: any APIProtocol,
        editing purchase: Purchase? = nil,
        onDone: @escaping (PurchaseFormOutcome) -> Void
    ) {
        _model = State(initialValue: PurchaseFormViewModel(api: api, editing: purchase))
        self.onDone = onDone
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
                Section {
                    // Not a `LabeledContent`: it cuts the help short to leave the field half the row.
                    HStack(spacing: 4) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Prix payé")
                            Text("Laisse vide si on te l'a offert")
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                        }
                        .layoutPriority(1)
                        .accessibilityHidden(true)
                        TextField("Offert", text: $model.priceText)
                            .keyboardType(.decimalPad)
                            .multilineTextAlignment(.trailing)
                            .frame(minWidth: 80, maxWidth: .infinity)
                            .accessibilityLabel("Prix payé")
                            .accessibilityHint("Laisse vide si on te l'a offert")
                        Text("€").foregroundStyle(.secondary)
                    }
                    DatePicker("Date d'achat", selection: $model.date, in: ...Date(), displayedComponents: .date)
                } header: {
                    Text("Achat")
                }
                .disabled(model.step != .purchase)
                .opacity(model.step == .purchase ? 1 : 0.45)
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
                ToolbarItem(placement: .cancellationAction) {
                    Button("Annuler") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(
                        model.isEditing ? "Enregistrer l'achat" : "Créer l'achat",
                        systemImage: "checkmark"
                    ) { save() }
                        .labelStyle(.iconOnly)
                        .disabled(!model.canSubmit || model.isSaving)
                }
            }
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
                        types: model.tileTypes,
                        setCode: model.setCode ?? "",
                        referenceCount: { model.referenceCount(of: $0) },
                        isEnabled: { model.isTypeEnabled($0) },
                        onChoose: { model.chooseType($0) }
                    )
                    if model.canShowAllTypes {
                        Button("Mon produit n'est pas dans la liste") { model.showAllTypes() }
                    }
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
                if !model.isLinked {
                    Button("Mon produit n'est pas dans la liste") { model.enterManually() }
                }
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
            if model.canChangeType {
                Button("Changer de type") { model.changeType() }
                    .textCase(nil)
            }
        }
    }

    private func image(of reference: ProductReference) -> some View {
        SealedProductImageView(
            imagePath: reference.image_url,
            type: reference.product_type,
            setCode: model.setCode ?? ""
        )
    }

    private func save() {
        Task {
            guard await model.submit() else { return }
            onDone(model.createdPurchase.map { .created($0) } ?? .saved)
            dismiss()
        }
    }

    private func delete() {
        Task {
            if await model.delete() {
                onDone(.deleted)
                dismiss()
            }
        }
    }
}
