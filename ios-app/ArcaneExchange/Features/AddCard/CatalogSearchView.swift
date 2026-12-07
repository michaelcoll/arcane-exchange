import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The catalog search of the scan batch corrections: search by English or French name, pick the
/// impression by its image.
struct CatalogSearchView: View {
    @State private var model: CatalogSearchViewModel
    private let title: String
    private let onPick: (SearchCard) -> Void
    @Environment(\.dismiss) private var dismiss

    /// Hands the impression picked to `onPick` and closes.
    init(search: CatalogSearchViewModel, title: String, onPick: @escaping (SearchCard) -> Void) {
        self.title = title
        self.onPick = onPick
        _model = State(initialValue: search)
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                setField
                content
            }
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .searchable(
                text: $model.query,
                placement: .navigationBarDrawer(displayMode: .always),
                prompt: "Nom en français ou en anglais"
            )
            .task(id: model.searchKey) { await model.search() }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Fermer") { dismiss() }
                }
            }
        }
    }

    private var setField: some View {
        TextField("Set (ex. FDN)", text: $model.setCode)
            .textInputAutocapitalization(.characters)
            .autocorrectionDisabled()
            .textFieldStyle(.roundedBorder)
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
    }

    @ViewBuilder private var content: some View {
        if !model.hasQuery {
            ContentUnavailableView(
                "Cherche une carte",
                systemImage: "magnifyingglass",
                description: Text("Entre son nom, en français ou en anglais.")
            )
        } else {
            switch model.paginator.phase {
            case .firstLoad:
                ProgressView()
                    .controlSize(.large)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            case let .failed(message):
                ContentUnavailableView {
                    Label("Recherche impossible", systemImage: "exclamationmark.triangle")
                } description: {
                    Text(message)
                } actions: {
                    Button("Réessayer") { Task { await model.paginator.reload() } }
                }
            case .empty:
                ContentUnavailableView.search(text: model.query)
            case .content:
                results
            }
        }
    }

    private var results: some View {
        List {
            ForEach(model.paginator.items, id: \.self) { card in
                Button {
                    onPick(card)
                    dismiss()
                } label: {
                    CatalogCardRow(card: card)
                }
                .buttonStyle(.plain)
                .task { await model.paginator.loadMore(after: card) }
            }
            if model.paginator.state == .loadingMore {
                ProgressView().frame(maxWidth: .infinity)
            }
        }
        .listStyle(.plain)
    }
}

#Preview {
    CatalogSearchView(
        search: CatalogSearchViewModel(api: APIClientFactory.preview),
        title: "Remplacer la carte"
    ) { _ in }
}
