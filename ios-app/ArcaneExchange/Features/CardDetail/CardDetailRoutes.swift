import APIClient
import ArcaneExchangeCore
import SwiftUI

/// Routes pushed onto whichever `NavigationStack` shows a card. Both carry the card's base
/// info only: whatever is private to the player is loaded by the screen itself.
struct CardDetailRoute: Hashable {
    let card: CardBaseInfo
}

struct CardOffersRoute: Hashable {
    let card: CardBaseInfo
}

/// A modifier rather than a plain extension: the card screens are built from the environment's API.
private struct CardBrowsingDestinations: ViewModifier {
    @Environment(\.api) private var api

    func body(content: Content) -> some View {
        content
            .navigationDestination(for: SearchResultsRoute.self) { SearchResultsView(route: $0, api: api) }
            .navigationDestination(for: CardDetailRoute.self) { CardDetailView(card: $0.card, api: api) }
            .navigationDestination(for: CardOffersRoute.self) { CardOffersView(card: $0.card, api: api) }
            .purchaseDetailDestination()
    }
}

/// The purchase an "Ouverte dans" row opens. A modifier for the same reason as above.
private struct PurchaseDetailDestination: ViewModifier {
    @Environment(\.api) private var api

    func body(content: Content) -> some View {
        content.navigationDestination(for: Purchase.self) { PurchaseDetailView(purchase: $0, api: api) }
    }
}

extension View {
    /// Registers the destination of a purchase's detail. Every stack that shows the card
    /// screen needs it, since the card's "Ouverte dans" section leads there.
    func purchaseDetailDestination() -> some View {
        modifier(PurchaseDetailDestination())
    }
}

extension View {
    /// Registers the card-browsing chain — a player or free-text search, a card, its owners,
    /// the purchase a card was opened in — on the enclosing `NavigationStack`.
    ///
    /// Shared by the Rechercher and Échanges tabs, which both reach it. The Collection tab
    /// keeps its own registration: its card destination carries a zoom transition from the
    /// grid, which has no meaning from a rail or a search result.
    func cardBrowsingDestinations() -> some View {
        modifier(CardBrowsingDestinations())
    }
}
