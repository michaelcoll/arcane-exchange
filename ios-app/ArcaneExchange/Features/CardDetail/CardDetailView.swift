import APIClient
import ArcaneExchangeCore
import SwiftUI

/// Pushed card screen (`ScrCard` in the iOS mockup): artwork, the price of each finish with its
/// 30-day chart, and — when the card is in the user's collection — their own copies.
/// It opens with the card's base info and loads every other section itself.
struct CardDetailView: View {
    let card: CardBaseInfo

    @State private var model: CardDetailViewModel
    @State private var entrySheet: EntrySheet?
    @Environment(\.tradeNavigator) private var openTrade
    @Environment(CollectionImportSignal.self) private var importSignal
    private let api: any APIProtocol

    init(card: CardBaseInfo, api: any APIProtocol) {
        self.card = card
        self.api = api
        _model = State(initialValue: CardDetailViewModel(card: card, api: api))
    }

    var body: some View {
        ScrollView {
            VStack(spacing: 20) {
                CardDetailArtwork(card: card)
                header
                if model.isReserved {
                    CardReservedBanner()
                }
                CardPriceGuide(prices: model.finishPrices, initialFoil: model.initialFoil)
                if model.showsNotInCollection {
                    notInCollection
                }
                if model.showsCollection {
                    CardOwnedCopies(
                        rows: model.ownedRows,
                        onEdit: { entrySheet = .edit($0) }
                    )
                }
                openedInSection
                offersSection
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 20)
            .frame(maxWidth: .infinity)
        }
        .background { AuroraBackground() }
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if model.proposesAddition {
                ToolbarItem(placement: .primaryAction) {
                    Button("Ajouter à ma collection", systemImage: "plus") { entrySheet = .add }
                }
            }
        }
        .sheet(item: $entrySheet) { entrySheet in
            CollectionEntrySheet(
                model: sheetModel(for: entrySheet),
                onSaved: {
                    self.entrySheet = nil
                    collectionDidChange()
                },
                onChanged: collectionDidChange
            )
        }
        .task { await model.loadHistory() }
        .task { await model.loadSetName() }
        .task { await model.loadOffers() }
        .task { await model.collection.load() }
        .task { await model.loadOpenedIn() }
        .alert(
            "Échange impossible",
            isPresented: Binding(get: { model.tradeOpener.startError != nil }, set: {
                if !$0 {
                    model.tradeOpener.startError = nil
                }
            }),
            actions: { Button("OK", role: .cancel) { model.tradeOpener.startError = nil } },
            message: { Text(model.tradeOpener.startError ?? "") }
        )
    }

    // MARK: Header

    private var header: some View {
        VStack(spacing: 4) {
            Text(card.name)
                .font(.title2.weight(.semibold))
                .multilineTextAlignment(.center)
            CardSetLine(card: card, setName: model.setName, isSetKnown: model.isSetKnown)
        }
    }

    // MARK: Collection

    /// Replaces "Dans ma collection" while the player has no copy of the card, in any finish.
    private var notInCollection: some View {
        CardDetailGroup(header: "Dans ma collection") {
            HStack(spacing: 12) {
                Image(systemName: "square.stack")
                    .font(.title2)
                    .foregroundStyle(.secondary)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text("Pas encore dans ta collection")
                        .font(.subheadline.weight(.semibold))
                    Text("Tu l'as déjà ? Ajoute-la sans passer par un import.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer(minLength: 12)
                Button("Ajouter") { entrySheet = .add }
                    .buttonStyle(.borderedProminent)
            }
            .padding(.vertical, 12)
        }
    }

    private func collectionDidChange() {
        Task { await model.collection.load() }
        importSignal.collectionChanged()
    }

    private func sheetModel(for entrySheet: EntrySheet) -> CollectionEntrySheetViewModel {
        switch entrySheet {
        case .add:
            CollectionEntrySheetViewModel(card: card, trend: model.priceGuide?.trend, api: api)
        case let .edit(entry):
            CollectionEntrySheetViewModel(entry: entry, api: api)
        }
    }

    // MARK: Offers

    /// Every offer of the page, one row each, reserved ones last. Absent while loading and when
    /// nobody else offers the card; when the read failed, the section says so instead of
    /// pretending there is none.
    @ViewBuilder private var offersSection: some View {
        if case let .loaded(offers, total) = model.offers, !offers.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                CardDetailGroup(header: CollectionCopy.offerCount(total)) {
                    ForEach(Array(offers.enumerated()), id: \.element.id) { index, offer in
                        if index > 0 {
                            Divider()
                        }
                        CardOfferRow(
                            offer: offer,
                            isStarting: model.tradeOpener.startingWith == offer.id,
                            // A reserved copy is locked into someone else's accepted trade.
                            action: offer.reserved ? nil : { start(offer) }
                        )
                    }
                }
                if model.hasReservedOffer {
                    Text("""
                    Une offre réservée est engagée dans un échange déjà accepté : \
                    elle ne peut pas être demandée pour l'instant.
                    """)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, 4)
                }
            }
        } else if model.offers == .failed {
            CardDetailGroup(header: "Offres") {
                Text("Impossible de charger les offres pour l'instant.")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.vertical, 13)
            }
        }
    }

    /// Informative: the sealed products the card came out of, each one opening its purchase.
    /// Absent when there is none or the read failed.
    @ViewBuilder private var openedInSection: some View {
        if model.showsOpenedIn {
            CardDetailGroup(header: "Ouverte dans") {
                ForEach(Array(model.openedIn.enumerated()), id: \.element.id) { index, purchase in
                    if index > 0 {
                        Divider()
                    }
                    NavigationLink(value: purchase) {
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(PurchaseCopy.title(of: purchase))
                                    .font(.subheadline)
                                Text(PurchaseDate.display(purchase.purchased_on))
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer(minLength: 12)
                            Image(systemName: "chevron.right")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.tertiary)
                        }
                        .contentShape(Rectangle())
                        .padding(.vertical, 10)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    private func start(_ offer: CardOffer) {
        Task {
            if let route = await model.tradeOpener.start(with: offer) {
                openTrade(route)
            }
        }
    }
}

/// What the sheet of the card screen opens on: a new addition, or one entry of the card.
private enum EntrySheet: Identifiable {
    case add
    case edit(CollectionEntryDetail)

    var id: String {
        switch self {
        case .add: "add"
        case let .edit(entry): entry.id
        }
    }
}

#Preview {
    NavigationStack {
        CardDetailView(
            card: CardBaseInfo(
                setCode: "SOA",
                collectorNumber: "243",
                languageCode: "fr",
                foil: true,
                name: "The Soul Stone",
                rarityCode: "M"
            ),
            api: APIClientFactory.preview
        )
    }
    .environment(CollectionImportSignal())
}
