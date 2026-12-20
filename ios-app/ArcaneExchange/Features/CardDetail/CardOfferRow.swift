import ArcaneExchangeCore
import SwiftUI

/// One offer (`IRow` in the mockup), laid out like a "Dans ma collection" row: avatar, then the
/// handle over the foil and language tags and `×quantity`, the price large on the right (nothing
/// without a known price), and either an "Échanger" pill or the lock of an offer reserved by
/// someone else's accepted trade. A reserved row is dimmed, its lock apart, and does not react.
///
/// The whole row is the button, not just the pill — the mockup draws the pill as the affordance
/// but a thumb-sized target beats a 70-point one. The pill is therefore decoration, not a
/// nested control.
struct CardOfferRow: View {
    let offer: CardOffer
    let isStarting: Bool
    /// `nil` for a reserved copy, which cannot be asked for.
    let action: (() -> Void)?

    var body: some View {
        if let action {
            Button(action: action) { content }
                .buttonStyle(.plain)
                .disabled(isStarting)
        } else {
            content
        }
    }

    private var content: some View {
        HStack(spacing: 12) {
            HStack(spacing: 12) {
                PlayerAvatar(username: offer.owner_username, size: 34)
                VStack(alignment: .leading, spacing: 5) {
                    UsernameLabel(username: offer.owner_username)
                        .font(.subheadline.weight(.semibold))
                        .lineLimit(1)
                        .truncationMode(.tail)
                    tags
                }
                Spacer(minLength: 8)
                if let price = offer.selling_price {
                    Text(Price.euros(cents: Int(price)))
                        .font(.headline.monospacedDigit())
                        .foregroundStyle(Palette.primary)
                        .lineLimit(1)
                        .fixedSize()
                        .layoutPriority(1)
                }
            }
            .opacity(offer.reserved ? 0.5 : 1)
            trailing
        }
        .padding(.vertical, 12)
        .contentShape(Rectangle())
    }

    private var tags: some View {
        HStack(spacing: 6) {
            if offer.foil {
                FoilTag()
            }
            LanguageTag(code: offer.language_code)
            Text("×\(offer.quantity)")
                .font(.caption.monospacedDigit())
                .foregroundStyle(.secondary)
                .lineLimit(1)
        }
    }

    @ViewBuilder private var trailing: some View {
        if isStarting {
            ProgressView()
        } else if action != nil {
            // Decoration: the row itself carries the tap, so this must not be a `Button`.
            Text("Échanger")
                .font(.footnote.weight(.semibold))
                .foregroundStyle(Palette.primaryInk)
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
                .background(Palette.primary.opacity(0.12), in: Capsule())
                .fixedSize()
        } else if offer.reserved {
            Image(systemName: "lock.fill")
                .font(.footnote)
                .foregroundStyle(Palette.secondary)
                .accessibilityLabel("Réservée")
        }
    }
}

#Preview("Disponible") {
    List {
        CardOfferRow(
            offer: .init(
                foil: false, language_code: "EN", owner_username: "mizzix_42",
                quantity: 1, reserved: false, selling_price: 2950
            ),
            isStarting: false,
            action: {}
        )
    }
}

#Preview("En cours") {
    List {
        CardOfferRow(
            offer: .init(
                foil: false, language_code: "EN", owner_username: "selesnya_lea",
                quantity: 2, reserved: false, selling_price: 3100
            ),
            isStarting: true,
            action: {}
        )
    }
}

#Preview("Réservée") {
    List {
        CardOfferRow(
            offer: .init(
                foil: false, language_code: "EN", owner_username: "mono_black_max",
                quantity: 1, reserved: true, selling_price: 2880
            ),
            isStarting: false,
            action: nil
        )
    }
}

#Preview("Foil") {
    List {
        CardOfferRow(
            offer: .init(
                foil: true, language_code: "FR", owner_username: "un_pseudo_vraiment_beaucoup_trop_long_pour_la_ligne",
                quantity: 3, reserved: false, selling_price: 12490
            ),
            isStarting: false,
            action: {}
        )
    }
}

#Preview("Foil réservée") {
    List {
        CardOfferRow(
            offer: .init(
                foil: true, language_code: "FR", owner_username: "mono_black_max",
                quantity: 1, reserved: true, selling_price: 11800
            ),
            isStarting: false,
            action: nil
        )
    }
}

#Preview("Sans prix") {
    List {
        CardOfferRow(
            offer: .init(
                foil: false, language_code: "EN", owner_username: "guest",
                quantity: 1, reserved: false, selling_price: nil
            ),
            isStarting: false,
            action: {}
        )
    }
}
