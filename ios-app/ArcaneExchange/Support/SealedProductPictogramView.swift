import ArcaneExchangeCore
import SwiftUI

/// What a sealed product shows while it has no image: the pictogram of its type, with the symbol
/// of its set over it.
struct SealedProductPictogramView: View {
    let type: SealedProductType
    let setCode: String
    var size: CGFloat = 44

    var body: some View {
        Image(systemName: SealedProductPictogram.symbolName(for: type))
            .font(.system(size: size * 0.55))
            .foregroundStyle(.secondary)
            .frame(width: size, height: size)
            .background(.quaternary, in: RoundedRectangle(cornerRadius: size * 0.2, style: .continuous))
            .overlay(alignment: .bottomTrailing) {
                SetSymbol(setCode: setCode, size: size * 0.4)
                    .foregroundStyle(.primary)
                    .padding(2)
            }
            .accessibilityHidden(true)
    }
}

#Preview {
    HStack(spacing: 12) {
        ForEach(SealedProductType.allCases, id: \.self) { type in
            SealedProductPictogramView(type: type, setCode: "FDN")
        }
    }
    .padding()
}
