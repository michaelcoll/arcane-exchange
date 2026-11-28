import ArcaneExchangeCore
import NukeUI
import SwiftUI

/// The image of a sealed product, square, through `ArtworkPipeline`.
///
/// A product with no image (not linked to a reference, or its image not downloaded yet) or whose
/// image fails to load shows the pictogram of its type with its set's symbol over it, never a
/// broken image — and never a network call for it.
struct SealedProductImageView: View {
    /// The path the API gives (`image_url`), relative to the frontend; nil without image.
    let imagePath: String?
    let type: SealedProductType
    let setCode: String
    var size: CGFloat = 44

    var body: some View {
        if let url = CardArtwork.url(imagePath: imagePath) {
            LazyImage(url: url) { state in
                if let image = state.image {
                    image.resizable().scaledToFit()
                } else {
                    pictogram
                }
            }
            .frame(width: size, height: size)
            .clipShape(RoundedRectangle(cornerRadius: size * 0.2, style: .continuous))
            .accessibilityHidden(true)
        } else {
            pictogram
        }
    }

    private var pictogram: some View {
        SealedProductPictogramView(type: type, setCode: setCode, size: size)
    }
}

#Preview {
    HStack(spacing: 12) {
        SealedProductImageView(imagePath: nil, type: .BOOSTER, setCode: "FDN")
        SealedProductImageView(imagePath: "/product-images/missing.webp", type: .DISPLAY, setCode: "FDN")
    }
    .padding()
}
