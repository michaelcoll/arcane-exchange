import ArcaneExchangeCore
import SwiftUI

/// A card pushed from the grid: the Collection stack opens its detail with a zoom from the
/// tapped cell, which a `CardDetailRoute` pushed from anywhere else must not get.
struct CollectionCardRoute: Hashable {
    let card: CardBaseInfo
}

struct CollectionCardGrid: View {
    let cards: [CollectionCard]
    let isLoadingMore: Bool
    let summary: String
    @Binding var filters: CollectionFilters
    let cardTransition: Namespace.ID
    let onFilterTap: () -> Void
    let onCardAppear: (CollectionCard) async -> Void

    private let columns = [GridItem(.adaptive(minimum: 140), spacing: 14)]

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 14) {
                CollectionFilterRail(
                    filters: $filters,
                    sortOptions: SortField.collectionOptions,
                    onFilterTap: onFilterTap
                )

                Text(summary)
                    .font(.caption)
                    .textCase(.uppercase)
                    .foregroundStyle(.secondary)

                LazyVGrid(columns: columns, spacing: 18) {
                    ForEach(cards, id: \.self) { card in
                        let base = CardBaseInfo(card)
                        NavigationLink(value: CollectionCardRoute(card: base)) {
                            CollectionCardCell(card: card)
                        }
                        .buttonStyle(.plain)
                        .matchedTransitionSource(id: base, in: cardTransition)
                        .task { await onCardAppear(card) }
                    }
                }

                if isLoadingMore {
                    ProgressView()
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 8)
                }
            }
            .padding(.horizontal, 16)
            .padding(.bottom, 24)
        }
    }
}

#Preview {
    @Previewable @Namespace var cardTransition
    NavigationStack {
        CollectionCardGrid(
            cards: CollectionCard.previewGrid,
            isLoadingMore: true,
            summary: "42 cartes · triées par prix",
            filters: .constant(CollectionFilters()),
            cardTransition: cardTransition,
            onFilterTap: {},
            onCardAppear: { _ in }
        )
    }
}
