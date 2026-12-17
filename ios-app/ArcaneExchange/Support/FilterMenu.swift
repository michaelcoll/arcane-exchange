import ArcaneExchangeCore
import SwiftUI

/// The filter button of a card grid's navigation bar: the axes the screen has, the sort, the
/// rarities and the sets in one native menu, and a badge counting the filters active. Added to a
/// screen with `filterMenu(...)`.
private struct FilterMenu: View {
    @Binding var filters: CollectionFilters
    let sortOptions: [SortField]
    let sets: [SetInfo]
    /// The player's binders: empty on a screen without the filter, which hides the entry.
    let binders: [Binder]
    /// The axes of the screen: `nil` when it has none.
    let possession: Binding<PossessionAxis>?
    let offer: Binding<OfferAxis>?
    @Binding var isShowingSets: Bool
    @Binding var isShowingBinders: Bool

    var body: some View {
        Menu {
            if let possession {
                Picker("Possession", selection: possession) {
                    ForEach(PossessionAxis.allCases, id: \.self) { Text($0.label) }
                }
                .pickerStyle(.inline)
            }

            if let offer {
                Picker("Offre", selection: offer) {
                    ForEach(OfferAxis.allCases, id: \.self) { Text($0.label) }
                }
                .pickerStyle(.inline)
            }

            Section {
                sortMenu
                raritiesMenu
                Button("Sets…", systemImage: "square.stack.3d.up") { isShowingSets = true }
                    .disabled(sets.isEmpty)
                if !binders.isEmpty {
                    Button {
                        isShowingBinders = true
                    } label: {
                        Label("Binders…", systemImage: "books.vertical")
                        Text(CollectionCopy.binderFilterValue(selected: filters.binders.count))
                    }
                }
            }

            if filters.activeCount > 0 {
                Section {
                    // Clears the filters only: the sort and the axes are kept.
                    Button("Effacer les filtres", systemImage: "xmark.circle", role: .destructive) {
                        filters.clearAll()
                    }
                }
            }
        } label: {
            Label("Filtres", systemImage: "line.3.horizontal.decrease")
        }
        .badge(filters.activeCount)
    }

    private var sortMenu: some View {
        Menu {
            if sortOptions.count > 1 {
                Picker("Trier par", selection: $filters.sortBy) {
                    ForEach(sortOptions, id: \.self) { Text($0.label).tag($0) }
                }
                .pickerStyle(.inline)
            }
            Picker("Ordre", selection: $filters.sortDir) {
                ForEach([SortDirection.desc, .asc], id: \.self) { direction in
                    Label(direction.label, systemImage: direction.icon).tag(direction)
                }
            }
            .pickerStyle(.inline)
        } label: {
            Label("Trier par", systemImage: filters.sortDir.icon)
            Text(filters.sortBy.label)
        }
    }

    /// The menu stays open after a choice, so several rarities can be picked in a row; iOS
    /// closes the submenu itself.
    private var raritiesMenu: some View {
        Menu {
            ForEach(RarityCode.allCases, id: \.self) { rarity in
                Toggle(rarity.label, isOn: rarityBinding(rarity))
            }
        } label: {
            Label("Raretés", systemImage: "diamond")
            Text(CollectionCopy.raritySelection(selected: filters.rarities.count))
        }
        .menuActionDismissBehavior(.disabled)
    }

    private func rarityBinding(_ rarity: RarityCode) -> Binding<Bool> {
        Binding(
            get: { filters.rarities.contains(rarity) },
            set: { isOn in
                if isOn {
                    filters.rarities.insert(rarity)
                } else {
                    filters.rarities.remove(rarity)
                }
            }
        )
    }
}

/// Adds the filter menu to the navigation bar, and the sheet of the sets, too many for a menu.
///
/// The sheet hangs on the screen, not on the menu: the system rebuilds the bar's items when the
/// grid gives way to the empty screen, which would close a sheet they hold.
private struct FilterMenuModifier: ViewModifier {
    @Binding var filters: CollectionFilters
    let sortOptions: [SortField]
    let sets: [SetInfo]
    let binders: [Binder]
    let possession: Binding<PossessionAxis>?
    let offer: Binding<OfferAxis>?
    let isHidden: Bool

    @State private var isShowingSets = false
    @State private var isShowingBinders = false

    func body(content: Content) -> some View {
        content
            .toolbar {
                if !isHidden {
                    ToolbarItem(placement: .topBarTrailing) {
                        FilterMenu(
                            filters: $filters,
                            sortOptions: sortOptions,
                            sets: sets,
                            binders: binders,
                            possession: possession,
                            offer: offer,
                            isShowingSets: $isShowingSets,
                            isShowingBinders: $isShowingBinders
                        )
                    }
                }
            }
            .sheet(isPresented: $isShowingSets) {
                SetsSheet(selection: $filters.sets, sets: sets)
            }
            .sheet(isPresented: $isShowingBinders) {
                BindersSheet(selection: $filters.binders, binders: binders)
            }
    }
}

/// Both go on the screen, not on its grid: the menu stays in the bar while loading, on an error
/// and on an empty grid, so a filter can still be corrected.
extension View {
    /// The filter menu of My Collection, a screen without axes. The player's binders get an entry.
    func filterMenu(
        filters: Binding<CollectionFilters>,
        sortOptions: [SortField],
        sets: [SetInfo],
        binders: [Binder]
    ) -> some View {
        modifier(FilterMenuModifier(
            filters: filters,
            sortOptions: sortOptions,
            sets: sets,
            binders: binders,
            possession: nil,
            offer: nil,
            isHidden: false
        ))
    }

    /// The filter menu of a search screen: its filters, sets and axes.
    func filterMenu(results: SearchResultsViewModel, isHidden: Bool = false) -> some View {
        let model = Bindable(results)
        return modifier(FilterMenuModifier(
            filters: model.filters,
            sortOptions: results.target.sortOptions,
            sets: results.sets,
            binders: [],
            possession: model.axes.possession,
            offer: results.target.offersOfferAxis ? model.axes.offer : nil,
            isHidden: isHidden
        ))
    }
}
