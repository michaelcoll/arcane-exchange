import APIClient
import ArcaneExchangeCore
import SwiftUI

/// No `#Preview` here on purpose: the screen builds a Clerk-backed `accountToolbar()` and hits
/// the API on `.task`, which hangs and crashes the Xcode preview agent. The pieces it composes
/// (`CollectionCardGrid`, `CollectionCardCell`, `CollectionFilterRail`, `CollectionEmptyView`,
/// `CollectionErrorView`) carry the previews instead.
struct CollectionView: View {
    @State private var model: CollectionViewModel
    private let api: any APIProtocol
    @State private var isShowingFilters = false
    @Environment(CollectionImportSignal.self) private var importSignal
    @State private var isShowingAddCard = false
    @State private var path = NavigationPath()
    @Namespace private var cardTransition

    init(api: any APIProtocol) {
        self.api = api
        _model = State(initialValue: CollectionViewModel(api: api))
    }

    var body: some View {
        NavigationStack(path: $path) {
            content
                .navigationTitle("Ma collection")
                .navigationBarTitleDisplayMode(.inline)
                .accountToolbar()
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button(action: { isShowingAddCard = true }, label: {
                            Label("Ajouter une carte", systemImage: "plus")
                        })
                    }
                    ToolbarItem(placement: .topBarTrailing) {
                        NavigationLink {
                            PurchasesView(api: api)
                        } label: {
                            Label("Achats scellés", systemImage: "shippingbox")
                        }
                    }
                }
                .refreshableToCompletion { await model.paginator.reload() }
                .task { await model.loadInitiallyIfNeeded() }
                .task { await model.loadSetsIfNeeded() }
                // The import has replaced the whole collection (it runs from the Settings, on any tab).
                .onChange(of: importSignal.collectionChanges) {
                    Task { await model.reloadAfterImport() }
                }
                .onChange(of: model.filters) {
                    Task { await model.paginator.reload() }
                }
                .navigationDestination(for: CollectionCardRoute.self) { route in
                    CardDetailView(card: route.card, api: api)
                        .navigationTransition(.zoom(sourceID: route.card, in: cardTransition))
                }
                // A card pushed from a purchase or a trade has no grid cell to zoom from.
                .navigationDestination(for: CardDetailRoute.self) { CardDetailView(card: $0.card, api: api) }
                .navigationDestination(for: CardOffersRoute.self) { route in
                    CardOffersView(card: route.card, api: api)
                }
                .purchaseDetailDestination()
                .tradeDestinations()
                .sheet(isPresented: $isShowingFilters) {
                    CollectionFiltersSheet(filters: $model.filters, sets: model.sets)
                }
                .sheet(isPresented: $isShowingAddCard) {
                    // The grid reads the prices view, which the server refreshes a few seconds
                    // later: the added copy shows at once only through the card's own screen.
                    CatalogSearchView(api: api) {
                        Task { await model.reloadAfterImport() }
                    }
                }
        }
        .tradeNavigation(path: $path)
    }

    @ViewBuilder private var content: some View {
        switch model.isWaitingForSets ? .firstLoad : model.paginator.phase {
        case .firstLoad:
            ProgressView()
                .controlSize(.large)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        case let .failed(error):
            CollectionErrorView(message: error) {
                Task { await model.paginator.reload() }
            }
        case .empty:
            CollectionEmptyView(hasActiveFilters: model.filters.activeCount > 0) {
                model.filters.clearAll()
            }
        case .content:
            CollectionCardGrid(
                cards: model.paginator.items,
                isLoadingMore: model.paginator.state == .loadingMore,
                summary: summary,
                filters: $model.filters,
                cardTransition: cardTransition,
                onFilterTap: { isShowingFilters = true },
                onCardAppear: { card in await model.paginator.loadMore(after: card) }
            )
        }
    }

    private var summary: String {
        CollectionCopy.sortedSummary(total: model.paginator.total, sortBy: model.filters.sortBy)
    }
}
