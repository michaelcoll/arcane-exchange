import Observation

/// App-wide signal raised each time the collection may have changed outside its own tab: when an
/// import finishes successfully, when its sheet closes while it is still tracked, or when copies
/// are added, edited, moved or removed from a card screen. Those live in Settings or in any tab
/// while the collection grid lives in its own: the grid watches `collectionChanges` to reload,
/// wherever the change came from.
@MainActor
@Observable
package final class CollectionImportSignal {
    /// Changes on every raise; only the change matters, not the value.
    package private(set) var collectionChanges = 0

    package init() {}

    package func collectionChanged() {
        collectionChanges += 1
    }
}
