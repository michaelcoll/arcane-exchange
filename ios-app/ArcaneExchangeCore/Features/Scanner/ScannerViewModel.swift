import Foundation

/// What the Scanner tab shows: the last card the camera recognised and the scan batch it feeds. It
/// is fed the text lines of every frame (`frame(lines:at:)`), by the camera in the app and by the
/// tests; it knows nothing of the camera itself.
///
/// A card retained by the stabiliser reaches `retain(_:)`, the one place it joins the batch. The
/// batch is a pure `ScanBatch`, saved through the injected storage at every change.
@MainActor
@Observable
package final class ScannerViewModel {
    /// The last card retained by the stabiliser, whether the batch took it or not.
    package private(set) var lastRecognised: RecognisedCard?
    /// The finish `lastRecognised` joined the batch in: the Foil switch when it was added.
    package private(set) var lastRecognisedFoil = false
    /// Counts the cards the batch took: drives the haptic feedback.
    package private(set) var recognitionCount = 0

    package private(set) var batch: ScanBatch {
        didSet { storage.save(batch) }
    }

    /// The Foil switch: the finish of the cards read from now on.
    package var foil = false
    /// While true, the frames are ignored: the list or a confirmation is open.
    package var isPaused = false
    /// The card the camera just added, as long as the toast offers to undo it. The view withdraws
    /// the offer after a few seconds (`dismissUndoOffer()`).
    package private(set) var undoOffer: RecognisedCard?

    /// The card the camera finds in the latest frame, drawn over the preview; nil when none.
    package private(set) var detectedCard: CardContour?

    package private(set) var cameraStatus = CameraStatus.starting
    /// True from the camera started to `stop()`, through a system interruption (background, call):
    /// the view keeps the screen awake meanwhile.
    /// `cameraStatus` stays `.running` after a stop, to keep the preview in place.
    package private(set) var isCameraRunning = false
    /// The camera, for the preview layer.
    package let camera: CameraScanner

    private let index: ScanIndexModel
    private var stabiliser = ReadingStabiliser()

    private let storage: any ScanBatchStorage

    private let prices: ScanBatchPrices

    /// `lastRecognised` lets a preview start from a card already read; the app starts from none.
    package init(
        index: ScanIndexModel,
        storage: any ScanBatchStorage,
        camera: CameraScanner = CameraScanner(),
        prices: ScanBatchPrices = ScanBatchPrices(api: nil),
        lastRecognised: RecognisedCard? = nil
    ) {
        self.index = index
        self.storage = storage
        self.camera = camera
        self.prices = prices
        self.lastRecognised = lastRecognised
        batch = storage.load() ?? ScanBatch()
    }

    /// Opens the camera (asking for access the first time) and feeds the frames in.
    package func start() async {
        camera.onFrame = { [weak self] lines, contour, time in
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    self?.detectedCard = contour
                    self?.frame(lines: lines, at: time)
                }
            }
        }
        cameraStatus = await camera.start()
        // Cancelled while the camera started: a `stop()` comes with the cancellation, whichever
        // runs first, and the screen must not stay awake after it.
        isCameraRunning = cameraStatus == .running && !Task.isCancelled
    }

    package func stop() {
        camera.stop()
        isCameraRunning = false
        detectedCard = nil
    }

    package func frame(lines: [String], at time: TimeInterval) {
        guard !isPaused else { return }
        let card = index.index.flatMap { CardRecogniser.recognise(lines: lines, in: $0) }
        if let retained = stabiliser.observe(card, hasText: !lines.isEmpty, at: time) {
            retain(retained)
        }
    }

    private func retain(_ card: RecognisedCard) {
        lastRecognised = card
        if batch.addFromCamera(card, foil: foil) {
            // A repeat read leaves the line, and so its finish, as it was.
            lastRecognisedFoil = foil
            undoOffer = card
            recognitionCount += 1
        }
    }

    package func undoLastAdd() {
        guard undoOffer != nil else { return }
        batch.undoLastCameraAdd()
        undoOffer = nil
    }

    package func dismissUndoOffer() {
        undoOffer = nil
    }

    /// Sets the quantity of a line, 0 removing it.
    package func setQuantity(_ quantity: Int, ofLine id: ScanBatchLine.Key) {
        batch.setQuantity(quantity, ofLine: id)
        undoOffer = nil
    }

    /// Corrections of a line (the list): each one withdraws the undo offer.
    package func setLanguage(_ language: CardLanguage, ofLine id: ScanBatchLine.Key) {
        batch.setLanguage(language, ofLine: id)
        undoOffer = nil
    }

    package func setFoil(_ foil: Bool, ofLine id: ScanBatchLine.Key) {
        batch.setFoil(foil, ofLine: id)
        undoOffer = nil
    }

    /// Asks for the trend prices of the batch: on opening and after each new card.
    package func refreshPrices() async {
        await prices.refresh(for: batch.lines)
    }

    /// What a line is worth in its finish and quantity; nil when the prices are hidden or unknown.
    package func lineCents(of line: ScanBatchLine) -> Int? {
        prices.cents(of: line)
    }

    /// What one copy of `lastRecognised` is worth in its finish, whatever the quantity of its line;
    /// nil before the prices arrive, when hidden or unknown.
    package var lastRecognisedUnitCents: Int? {
        lastRecognised.flatMap { prices.unitCents(of: $0.impression, foil: lastRecognisedFoil) }
    }

    /// The value of the batch, with the lines left out; nil when the prices are hidden.
    package var batchValue: BatchValue? {
        prices.value(of: batch)
    }

    /// Empties the batch, which gets a new identifier.
    package func clear() {
        batch.clear()
        undoOffer = nil
    }
}
