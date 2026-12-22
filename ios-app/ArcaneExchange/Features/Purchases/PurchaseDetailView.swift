import APIClient
import ArcaneExchangeCore
import SwiftUI

/// The detail of a sealed product: what it contained and the value of that content at today's trend
/// prices against its price, with the way to scan it and to edit or delete it.
///
/// No `#Preview` here on purpose: the screen loads the detail from the API on `.task`, which
/// hangs the Xcode preview agent. The pieces it composes (`PurchaseDetailHeader`,
/// `PurchaseSectionHeader`, `PurchaseContentGrid`,
/// `PurchaseRecoveredRing`) carry the previews instead.
struct PurchaseDetailView: View {
    @Environment(AppRouter.self) private var router
    @State private var model: PurchaseDetailViewModel
    @State private var isEditing = false
    @State private var wasDeleted = false
    @Environment(\.dismiss) private var dismiss
    private let api: any APIProtocol
    private let onChanged: () -> Void

    /// `onChanged` is called once the purchase was edited or deleted, so the list reloads.
    init(purchase: Purchase, api: any APIProtocol, onChanged: @escaping () -> Void = {}) {
        self.api = api
        _model = State(initialValue: PurchaseDetailViewModel(purchase: purchase, api: api))
        self.onChanged = onChanged
    }

    var body: some View {
        ScrollView {
            VStack(spacing: 20) {
                PurchaseDetailHeader(purchase: model.purchase, paidLabel: model.paidLabel)
                if model.isOpened {
                    openedContent
                } else {
                    scanButton
                }
            }
            .padding(.horizontal, 16)
            .padding(.bottom, 24)
        }
        .overlay {
            if let message = model.loadError {
                ContentUnavailableView {
                    Label("Achat indisponible", systemImage: "exclamationmark.triangle")
                } description: {
                    Text(message)
                } actions: {
                    Button("Réessayer") { Task { await model.load() } }
                }
            } else if !model.hasLoaded {
                ProgressView()
                    .controlSize(.large)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .task { await model.load() }
        .reloadAfterScan { await model.load() }
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button("Modifier l'achat", systemImage: "slider.horizontal.3") { isEditing = true }
            }
        }
        .fullScreenCover(isPresented: $isEditing, onDismiss: popIfDeleted) {
            PurchaseCreationView(api: api, editing: model.purchase) { outcome in
                switch outcome {
                case .deleted:
                    wasDeleted = true
                case .created, .saved:
                    Task { await model.load() }
                    onChanged()
                }
            }
        }
        .refreshableToCompletion { await model.load() }
    }

    /// The purchase deleted from the form is gone: once the form is closed, the list reloads and the
    /// detail pops.
    private func popIfDeleted() {
        guard wasDeleted else { return }
        onChanged()
        dismiss()
    }

    @ViewBuilder private var recoveredRing: some View {
        let percent = model.recoveredPercentLabel
        let gain = model.recoveredGainLabel
        if let ratio = model.recoveredRatio, let percent, let gain {
            PurchaseRecoveredRing(ratio: ratio, percentLabel: percent, gainLabel: gain)
                .frame(maxWidth: .infinity)
        } else if let ring = model.offeredRing {
            PurchaseOfferedRing(gainLabel: ring.gainLabel, accessibilityLabel: ring.accessibilityLabel)
                .frame(maxWidth: .infinity)
        }
    }

    /// The ring, the scan button, then the cards in two sections.
    private var openedContent: some View {
        VStack(alignment: .leading, spacing: 14) {
            recoveredRing
            if let withoutTrend = model.withoutTrendLabel {
                Text(withoutTrend)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity)
            }
            scanButton
            PurchaseSectionHeader(
                Label("À protéger · \(model.protectedQuantity)", systemImage: "shield"),
                trailing: model.protectedValueLabel
            )
            if model.protectedLines.isEmpty {
                Text("Aucune carte à 1 € ou plus dans ce produit.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            } else {
                PurchaseContentGrid(lines: model.protectedLines)
            }
            PurchaseSectionHeader(
                Label("Le reste · \(model.restQuantity)", systemImage: "square.stack"),
                trailing: "moins de 1 €"
            )
            .padding(.top, 8)
            PurchaseContentGrid(lines: model.visibleRestLines)
            if let more = model.showMoreLabel {
                Button(more) { model.showMoreRestLines() }
                    .frame(maxWidth: .infinity)
            }
        }
    }

    @ViewBuilder private var scanButton: some View {
        if model.showsScanButton {
            Button {
                router.scan(sealedProductID: model.purchase.id)
            } label: {
                Label("Scanner", systemImage: "viewfinder")
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
        }
    }
}
