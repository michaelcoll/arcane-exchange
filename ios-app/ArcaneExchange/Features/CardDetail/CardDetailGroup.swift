import SwiftUI

/// The mockup's `IGroup`: an uppercase caption over a rounded card of rows. Every block of
/// the card screen that is a list of facts is built from this.
struct CardDetailGroup<Content: View>: View {
    let header: String
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(header)
                .sectionCaptionStyle()
                .padding(.leading, 4)

            VStack(spacing: 0) { content }
                .padding(.horizontal, 14)
                .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        }
    }
}

#Preview {
    CardDetailGroup(header: "Dans ma collection") {
        Text("Exemplaires")
            .font(.subheadline)
            .padding(.vertical, 12)
    }
    .padding()
}
