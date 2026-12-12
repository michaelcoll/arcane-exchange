import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The sheet of the card screen that adds copies to the collection, edits one entry, moves its
/// copies to another binder, or removes it. One button validates, and its label follows the
/// action. A refusal stays in the model's `writeError`, shown as an alert, and the sheet stays open.
/// When the refusal came after a part of the edit was written, the card screen reads again anyway.
struct CollectionEntrySheet: View {
    @State private var model: CollectionEntrySheetViewModel
    /// Called once a write was accepted: the card screen closes the sheet and reads again.
    private let onSaved: () -> Void
    /// Called when a write failed after changing the entries: the card screen reads again and
    /// the sheet stays open.
    private let onChanged: () -> Void

    @Environment(\.dismiss) private var dismiss

    init(model: CollectionEntrySheetViewModel, onSaved: @escaping () -> Void, onChanged: @escaping () -> Void) {
        _model = State(initialValue: model)
        self.onSaved = onSaved
        self.onChanged = onChanged
    }

    var body: some View {
        @Bindable var model = model
        NavigationStack {
            Form {
                Section {
                    Stepper(
                        "Exemplaires : \(model.quantity)",
                        value: $model.quantity,
                        in: CollectionEntrySheetViewModel.quantityRange
                    )
                    Picker("Finition", selection: $model.foil) {
                        Text("Normale").tag(false)
                        Text("Foil").tag(true)
                    }
                    .pickerStyle(.segmented)
                    HStack {
                        Text("Prix d'achat")
                        TextField("Aucun", text: $model.priceText)
                            .keyboardType(.decimalPad)
                            .multilineTextAlignment(.trailing)
                        Text("€").foregroundStyle(.secondary)
                    }
                    if model.choosesLanguage {
                        Picker("Langue", selection: $model.language) {
                            ForEach(CardLanguage.allCases) { language in
                                Text(language.label).tag(language)
                            }
                        }
                    }
                }
                .disabled(model.fieldsAreLocked)
                // `disabled` alone leaves the labels and the price looking editable.
                .opacity(model.fieldsAreLocked ? 0.4 : 1)
                Section {
                    Picker("Binder", selection: $model.binderID) {
                        Text(BinderCopy.noBinder).tag(String?.none)
                        ForEach(model.binderChoices, id: \.id) { binder in
                            Text(binder.name).tag(String?.some(binder.id))
                        }
                    }
                    if model.action == .move {
                        Stepper(
                            model.movedQuantityLabel,
                            value: $model.movedQuantity,
                            in: model.movedQuantityRange
                        )
                    }
                } footer: {
                    if let note = model.note {
                        Text(note)
                    }
                }
                if model.canRemove {
                    Section {
                        Button("Retirer de ma collection", role: .destructive) {
                            Task {
                                if await model.remove() {
                                    onSaved()
                                }
                            }
                        }
                    }
                }
            }
            .disabled(model.isWriting)
            .navigationTitle(model.title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Annuler") { dismiss() }
                        .disabled(model.isWriting)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(model.buttonTitle) {
                        Task {
                            if await model.submit() {
                                onSaved()
                            } else if model.entriesChangedDespiteError {
                                onChanged()
                            }
                        }
                    }
                    .disabled(!model.canSubmit || model.isWriting)
                }
            }
            .task { await model.loadBinders() }
            .task { await model.loadMissingTrends() }
            .alert(
                model.action == .add ? "Ajout impossible" : "Modification impossible",
                isPresented: Binding(get: { model.writeError != nil }, set: {
                    if !$0 {
                        model.writeError = nil
                    }
                }),
                actions: { Button("OK", role: .cancel) { model.writeError = nil } },
                message: { Text(model.writeError ?? "") }
            )
        }
        .interactiveDismissDisabled(model.isWriting)
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }
}

#Preview("Ajouter") {
    Color.clear.sheet(isPresented: .constant(true)) {
        CollectionEntrySheet(
            model: CollectionEntrySheetViewModel(card: .preview, trend: 880, api: APIClientFactory.preview),
            onSaved: {},
            onChanged: {}
        )
    }
}

#Preview("Modifier") {
    Color.clear.sheet(isPresented: .constant(true)) {
        CollectionEntrySheet(
            model: CollectionEntrySheetViewModel(entry: .preview, api: APIClientFactory.preview),
            onSaved: {},
            onChanged: {}
        )
    }
}
