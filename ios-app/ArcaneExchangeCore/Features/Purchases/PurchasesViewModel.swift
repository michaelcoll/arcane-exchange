import APIClient
import Foundation

/// Backs the Achats scellés screen: the player's sealed products, most recent first, and the
/// deletion of one (`/purchases`). Creating a sealed product and editing a purchase is
/// `PurchaseFormViewModel`.
@MainActor
@Observable
package final class PurchasesViewModel {
    /// The largest page the API serves.
    private static var pageSize: Int32 {
        100
    }

    private let api: any APIProtocol

    /// Every sealed product is read before the list shows: one `fetch` runs all the pages, so the
    /// paginator never has a next page to ask for.
    package let paginator: Paginator<Purchase>

    /// Set when a deletion failed: the list is intact. French message, ready to show.
    package var writeError: String?
    /// Whether a deletion is waiting on the server: the screen holds still meanwhile.
    package private(set) var isWriting = false

    package init(api: any APIProtocol) {
        self.api = api
        paginator = Paginator(fetch: { _, _ in
            var items: [Purchase] = []
            var page: Int32 = 0
            while true {
                let query = Operations.list_purchases.Input.Query(
                    page: page,
                    page_size: PurchasesViewModel.pageSize,
                    kind: .sealed_product
                )
                let response = try await api.list_purchases(query: query).ok.body.json
                items += response.items
                page += 1
                if response.items.isEmpty || items.count >= Int(response.total) {
                    return PaginatorPage(items: items, total: items.count)
                }
            }
        })
    }

    /// Reloads from page 0: the first load, pull-to-refresh, and after a creation or an edit.
    package func reload() async {
        await paginator.reload()
    }

    /// Deletes the purchase, never a card of the collection, then reloads the list.
    package func delete(_ purchase: Purchase) async {
        isWriting = true
        defer { isWriting = false }
        do {
            _ = try await api.delete_purchase(path: .init(id: purchase.id)).noContent
        } catch {
            writeError = APIError.read(error).message
            return
        }
        await paginator.reload()
    }
}
