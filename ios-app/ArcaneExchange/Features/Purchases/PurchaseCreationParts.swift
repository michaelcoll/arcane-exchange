import ArcaneExchangeCore
import SwiftUI

/// The five type tiles of the creation: the pictogram of a type, its name and how many Product
/// references the chosen set has of it.
struct PurchaseTypeTiles: View {
    let setCode: String
    let referenceCount: (SealedProductType) -> Int
    let onChoose: (SealedProductType) -> Void

    var body: some View {
        LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 12) {
            ForEach(SealedProductType.allCases, id: \.self) { type in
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
        }
    }
}

#Preview("Types") {
    Form {
        Section("Produit · type") {
            PurchaseTypeTiles(
                setCode: "FDN",
                referenceCount: { $0 == .BOOSTER ? 2 : 0 },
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
