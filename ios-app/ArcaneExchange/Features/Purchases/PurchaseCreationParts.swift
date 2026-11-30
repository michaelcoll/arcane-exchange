import ArcaneExchangeCore
import SwiftUI

/// The type tiles of the creation: the pictogram of a type, its name and how many Product
/// references the chosen set has of it.
struct PurchaseTypeTiles: View {
    let types: [SealedProductType]
    let setCode: String
    let referenceCount: (SealedProductType) -> Int
    let isEnabled: (SealedProductType) -> Bool
    let onChoose: (SealedProductType) -> Void

    var body: some View {
        LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 12) {
            ForEach(types, id: \.self) { type in
                Button {
                    onChoose(type)
                } label: {
                    VStack(spacing: 6) {
                        SealedProductPictogramView(type: type, setCode: setCode, size: 56)
                        Text(PurchaseCopy.label(for: type))
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.primary)
                        Text(PurchaseCopy.references(referenceCount(type)))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 10)
                    .background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .disabled(!isEnabled(type))
            }
        }
        .padding(.vertical, 4)
    }
}

/// The product the creation ended on: the Product reference picked, or the type entered by hand
/// with an optional name.
struct PurchaseChosenProduct: View {
    let reference: ProductReference?
    let type: SealedProductType?
    let setCode: String
    @Binding var name: String
    let onChange: () -> Void

    var body: some View {
        if let reference {
            HStack(spacing: 12) {
                SealedProductImageView(imagePath: reference.image_url, type: reference.product_type, setCode: setCode)
                Text(reference.name)
                Spacer(minLength: 8)
                Button("Modifier", action: onChange)
            }
        } else if let type {
            HStack(spacing: 12) {
                SealedProductPictogramView(type: type, setCode: setCode)
                Text(PurchaseCopy.label(for: type))
                Spacer(minLength: 8)
                Button("Modifier", action: onChange)
            }
            TextField("Nom (facultatif)", text: $name)
        } else {
            HStack(spacing: 12) {
                Text(name)
                Spacer(minLength: 8)
                Button("Modifier", action: onChange)
            }
        }
    }
}

#Preview("Types") {
    Form {
        Section("Produit · type") {
            PurchaseTypeTiles(
                types: [.BOOSTER, .DISPLAY],
                setCode: "FDN",
                referenceCount: { $0 == .BOOSTER ? 2 : 1 },
                isEnabled: { _ in true },
                onChoose: { _ in }
            )
        }
    }
}

#Preview("Produit choisi") {
    @Previewable @State var name = ""
    Form {
        Section("Produit") {
            PurchaseChosenProduct(
                reference: ProductReference.previewReferences[0],
                type: nil,
                setCode: "FDN",
                name: $name,
                onChange: {}
            )
        }
        Section("Produit saisi") {
            PurchaseChosenProduct(
                reference: nil,
                type: .PRECONSTRUCTED_DECK,
                setCode: "FDN",
                name: $name,
                onChange: {}
            )
        }
    }
}

/// The sets to pick from, searchable: the picker of the form.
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
