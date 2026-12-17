import APIClient
import Foundation

/// Backs the Collection tab: one page-by-page `GET /collection` feed, plus the set list from
/// `GET /sets?owned=true` that the filter menu needs.
@MainActor
@Observable
package final class CollectionViewModel {
    /// Restored from the previous launch, and saved again on every change.
    package var filters: CollectionFilters {
        didSet { store.save(filters) }
    }

    /// The loaded cards and their loading state. Reload it whenever `filters` changes. Implicitly
    /// unwrapped on purpose: its `fetch` reads `filters`, so it is built in `init` once `self` is
    /// usable, and `@Observable` rules out `lazy` and a `let` assigned last.
    package private(set) var paginator: Paginator<CollectionCard>!

    package private(set) var sets: [SetInfo] = []

    /// The player's binders, for the filter menu. Empty until loaded: the entry stays hidden.
    package private(set) var binders: [Binder] = []

    /// True while the first load waits for the set list or the binder list, so the grid shows its spinner rather
    /// than the "no match" screen.
    package private(set) var isWaitingForSets = false

    /// The set-list request in flight. The first load and the view's own `.task` both ask for
    /// the sets: the second caller joins the first request instead of racing it.
    private let setsLoad = SharedLoad()

    /// Same as `setsLoad`, for the binder list.
    private let bindersLoad = SharedLoad()

    private let api: any APIProtocol
    private let store: CollectionFiltersStore

    package init(api: any APIProtocol, defaults: UserDefaults = .standard) {
        self.api = api
        store = CollectionFiltersStore(defaults: defaults)
        filters = store.load()
        paginator = .cardGrid(owner: self) { model, page, pageSize in
            try await model.fetchPage(page, pageSize: pageSize)
        }
    }

    /// First load only. The view's `.task` re-runs every time the screen re-appears (e.g. after
    /// popping a card detail); without this guard that would reload page 0 and throw away both
    /// the already-loaded pages and the user's scroll position.
    ///
    /// A restored set or binder filter waits for its list first, so a set no longer owned or a
    /// binder since deleted is dropped before the grid is asked for — not after an empty first page.
    package func loadInitiallyIfNeeded() async {
        guard paginator.items.isEmpty, paginator.state == .idle, !isWaitingForSets else { return }
        if !filters.sets.isEmpty || !filters.binders.isEmpty {
            isWaitingForSets = true
            if !filters.sets.isEmpty {
                await loadSetsIfNeeded()
            }
            if !filters.binders.isEmpty {
                await refreshBinders()
            }
            isWaitingForSets = false
        }
        await paginator.reload()
    }

    /// The import may have replaced the whole collection: its sets and binders included.
    package func reloadAfterImport() async {
        // A list requested before the import finished is stale: wait it out, then ask again.
        await setsLoad.wait()
        await bindersLoad.wait()
        await setsLoad.run(fetchSets)
        await bindersLoad.run(fetchBinders)
        await paginator.reload()
    }

    /// Sets owned by the user, for the filter menu. Loaded once, and silently: the menu can
    /// live without the list (rarities still work), so a failure here must not blank the grid.
    package func loadSetsIfNeeded() async {
        guard sets.isEmpty else { return }
        await setsLoad.run(fetchSets)
    }

    /// Binders of the player, for the filter menu. Asked each time the screen appears, since they
    /// are renamed, created and deleted from the Settings; the grid does not wait for it, and
    /// reloads only if a binder filter had to be dropped. Silent like the sets: a failure keeps
    /// the menu and the binder filter as they were.
    package func refreshBinders() async {
        await bindersLoad.run(fetchBinders)
    }

    /// Only a list that actually came back prunes the binder filter.
    private func fetchBinders() async {
        guard let owned = try? await api.list_binders().ok.body.json.binders else { return }
        binders = owned
        filters.dropBinders(notIn: binders)
    }

    /// Keeps the API order: most recent set first, sets without a date last. Only a list that
    /// actually came back prunes the set filter: a failed request says nothing about what the
    /// collection holds.
    private func fetchSets() async {
        guard let owned = try? await api.list_sets(query: .init(owned: true)).ok.body.json else {
            return
        }
        sets = owned
        filters.dropSets(notIn: sets)
    }

    private func fetchPage(_ page: Int32, pageSize: Int32) async throws -> PaginatorPage<CollectionCard> {
        let query = Operations.get_collection.Input.Query(
            page: page,
            page_size: pageSize,
            sort_by: filters.sortBy,
            sort_dir: filters.sortDir,
            rarity: filters.rarityQuery,
            sets: filters.setsQuery,
            binders: filters.bindersQuery
        )
        let response = try await api.get_collection(query: query).ok.body.json
        return PaginatorPage(items: response.items, total: Int(response.total))
    }
}

/// A request several callers may ask for at once: the later ones join the one in flight.
@MainActor
private final class SharedLoad {
    private var task: Task<Void, Never>?

    func run(_ work: @escaping @MainActor () async -> Void) async {
        if let task {
            return await task.value
        }
        let load = Task { await work() }
        task = load
        await load.value
        task = nil
    }

    func wait() async {
        await task?.value
    }
}
