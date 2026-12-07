import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The sheet of the card screen that adds copies to the collection (`AddCardSheet` in the iOS
/// mockup). It has no title: the player drags it down or taps the background to drop it. A
/// refusal stays in the model's `writeError`, shown as an alert, and the sheet stays open.
struct AddCardSheet: View {
    @State private var model: AddCardSheetViewModel
    private let onAdded: () -> Void

    init(card: CardBaseInfo, trend: Int32?, api: any APIProtocol, onAdded: @escaping () -> Void) {
        _model = State(initialValue: AddCardSheetViewModel(card: card, trend: trend, api: api))
        self.onAdded = onAdded
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                fields
                Text("Langue").sectionCaptionStyle().padding(.leading, 4)
                FlowLayout(spacing: 8) {
                    ForEach(CardLanguage.allCases) { language in
                        Chip(title: language.label, isOn: model.language == language) { model.language = language }
                    }
                }
                Text("Binder").sectionCaptionStyle().padding(.leading, 4)
                FlowLayout(spacing: 8) {
                    Chip(title: BinderCopy.noBinder, isOn: model.binderID == nil) { model.binderID = nil }
                    ForEach(model.binders, id: \.id) { binder in
                        Chip(title: binder.name, isOn: model.binderID == binder.id) { model.binderID = binder.id }
                    }
                }
                note
                Button {
                    Task {
                        if await model.add() {
                            onAdded()
                        }
                    }
                } label: {
                    Label(model.buttonTitle, systemImage: "plus")
                        .frame(maxWidth: .infinity)
                }
                .controlSize(.large)
                .disabled(!model.canSubmit || model.isWriting)
            }
            .padding(16)
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .task { await model.loadBinders() }
        .task { await model.loadOtherFinishTrend() }
        .alert(
            "Ajout impossible",
            isPresented: Binding(get: { model.writeError != nil }, set: {
                if !$0 {
                    model.writeError = nil
                }
            }),
            actions: { Button("OK", role: .cancel) { model.writeError = nil } },
            message: { Text(model.writeError ?? "") }
        )
    }

    private var fields: some View {
        VStack(spacing: 0) {
            Stepper(
                "Exemplaires : \(model.quantity)",
                value: $model.quantity,
                in: AddCardSheetViewModel.quantityRange
            )
            .padding(.vertical, 8)
            Divider()
            Picker("Finition", selection: $model.foil) {
                Text("Normale").tag(false)
                Text("Foil").tag(true)
            }
            .pickerStyle(.segmented)
            .padding(.vertical, 10)
            Divider()
            HStack {
                Text("Prix d'achat")
                TextField("Aucun", text: $model.priceText)
                    .keyboardType(.decimalPad)
                    .multilineTextAlignment(.trailing)
                Text("€").foregroundStyle(.secondary)
            }
            .padding(.vertical, 12)
        }
        .font(.subheadline)
        .padding(.horizontal, 14)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private var note: some View {
        Label(
            model.isTradable
                ? "\(model.binderName) est échangeable : les autres joueurs verront la carte."
                : model.binderID == nil
                ? "Sans binder : la carte compte dans ta valeur mais n'est pas proposée."
                : "Binder privé : la carte compte dans ta valeur mais n'est pas proposée.",
            systemImage: model.isTradable ? "arrow.left.arrow.right" : "lock"
        )
        .font(.footnote)
        .foregroundStyle(.secondary)
    }
}

/// A togglable pill (`.chip` in the mockup).
private struct Chip: View {
    let title: String
    let isOn: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(title)
                .font(.subheadline)
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
                .foregroundStyle(isOn ? Palette.onPrimary : Color.primary)
                .background(isOn ? Palette.primary : Color.secondary.opacity(0.15), in: Capsule())
        }
        // `.plain` keeps the system from restyling the capsule drawn above.
        .buttonStyle(.plain)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// Lays its subviews out in rows, wrapping to the next row when one does not fit.
private struct FlowLayout: Layout {
    var spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache _: inout ()) -> CGSize {
        arrange(in: proposal.width ?? .infinity, subviews: subviews).size
    }

    func placeSubviews(in bounds: CGRect, proposal _: ProposedViewSize, subviews: Subviews, cache _: inout ()) {
        let placed = arrange(in: bounds.width, subviews: subviews)
        for (subview, origin) in zip(subviews, placed.origins) {
            subview.place(at: CGPoint(x: bounds.minX + origin.x, y: bounds.minY + origin.y), proposal: .unspecified)
        }
    }

    private func arrange(in width: CGFloat, subviews: Subviews) -> (origins: [CGPoint], size: CGSize) {
        var origins: [CGPoint] = []
        var left: CGFloat = 0
        var top: CGFloat = 0
        var rowHeight: CGFloat = 0
        var widest: CGFloat = 0
        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if left > 0, left + size.width > width {
                left = 0
                top += rowHeight + spacing
                rowHeight = 0
            }
            origins.append(CGPoint(x: left, y: top))
            left += size.width + spacing
            rowHeight = max(rowHeight, size.height)
            widest = max(widest, left - spacing)
        }
        return (origins, CGSize(width: widest, height: top + rowHeight))
    }
}

#Preview {
    Color.clear.sheet(isPresented: .constant(true)) {
        AddCardSheet(card: .preview, trend: 880, api: APIClientFactory.preview, onAdded: {})
    }
}
