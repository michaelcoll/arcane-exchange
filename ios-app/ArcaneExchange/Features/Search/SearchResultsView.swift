import APIClient
import ArcaneExchangeCore
import SwiftUI

/// A player's tradable collection (`ScrResults` in the mockup), pushed from the player search:
/// a paginated card grid, its filters and axes behind the menu of the navigation bar.
struct SearchResultsView: View {
    let route: SearchResultsRoute

    @State private var model: SearchResultsViewModel

    init(route: SearchResultsRoute, api: any APIProtocol) {
        self.route = route
        _model = State(initialValue: SearchResultsViewModel(target: route.target, api: api))
    }

    var body: some View {
        SearchResultsGrid(model: model)
            .task { await model.loadInitiallyIfNeeded() }
            .navigationTitle(route.title)
            .navigationBarTitleDisplayMode(.inline)
            .filterMenu(results: model)
    }
}

/// The card grid of a search — same layout as the Collection tab. The filters and the axes are
/// not here: the screen offers them in the filter menu of its navigation bar.
struct SearchResultsGrid: View {
    @Bindable var model: SearchResultsViewModel

    private let columns = [GridItem(.adaptive(minimum: 140), spacing: 14)]

    private var target: SearchResultsRoute.Target {
        model.target
    }

    var body: some View {
        content
            .task(id: model.axes) { await model.loadSetsIfNeeded() }
            .onChange(of: model.filters) {
                Task { await model.paginator.reload() }
            }
            .onChange(of: model.axes) {
                Task { await model.paginator.reload() }
            }
    }

    @ViewBuilder private var content: some View {
        if model.isAwaitingQuery, model.paginator.items.isEmpty {
            ProgressView()
                .controlSize(.large)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            phaseContent
        }
    }

    @ViewBuilder private var phaseContent: some View {
        switch model.paginator.phase {
        case .firstLoad:
            ProgressView()
                .controlSize(.large)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        case let .failed(error):
            ContentUnavailableView(
                label: { Label("Recherche indisponible", systemImage: "exclamationmark.triangle") },
                description: { Text(error) },
                actions: { Button("Réessayer") { Task { await model.paginator.reload() } } }
            )
        case .empty:
            emptyState(SearchResultsEmptyState(filters: model.filters))
        case .content:
            grid
        }
    }

    @ViewBuilder private func emptyState(_ state: SearchResultsEmptyState) -> some View {
        let unavailable = ContentUnavailableView(
            label: { Label(state.title, systemImage: state.systemImage) },
            description: {
                if let message = state.message {
                    Text(message)
                }
            },
            actions: {
                if state.offersClearFilters {
                    // Clears the filters only: the sort is kept.
                    Button("Effacer les filtres") { model.filters.clearAll() }
                }
            }
        )
        if case let .player(username) = target {
            VStack(alignment: .leading, spacing: 14) {
                playerHeader(username)
                unavailable
            }
            .padding(.horizontal, 16)
        } else {
            unavailable
        }
    }

    private var grid: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 14) {
                if case let .player(username) = target {
                    playerHeader(username)
                }

                Text(CollectionCopy.sortedSummary(total: model.paginator.total, sortBy: model.filters.sortBy))
                    .font(.caption)
                    .textCase(.uppercase)
                    .foregroundStyle(.secondary)

                LazyVGrid(columns: columns, spacing: 18) {
                    ForEach(model.paginator.items, id: \.self) { card in
                        NavigationLink(value: CardDetailRoute(card: CardBaseInfo(card))) {
                            SearchCardCell(card: card)
                        }
                        .buttonStyle(.plain)
                        .task { await model.paginator.loadMore(after: card) }
                    }
                }

                if model.paginator.state == .loadingMore {
                    ProgressView()
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 8)
                }
            }
            .padding(.horizontal, 16)
            .padding(.bottom, 24)
        }
    }

    /// No card count here: the line right below already states how many tradable cards came
    /// back.
    private func playerHeader(_ username: String) -> some View {
        HStack(spacing: 12) {
            PlayerAvatar(username: username)
            UsernameLabel(username: username)
                .fontWeight(.semibold)
            Spacer(minLength: 0)
        }
        .padding(.vertical, 4)
    }
}

#Preview {
    NavigationStack {
        SearchResultsView(
            route: SearchResultsRoute(target: .player(username: "jace")),
            api: APIClientFactory.preview
        )
    }
}
