import APIClient
import Foundation
import OpenAPIRuntime

/// Backs the "Exporter vers ManaBox" row of Réglages: fetches the collection CSV, writes it to a
/// temporary file and exposes its URL, which the view hands to the system share sheet. A
/// cancelled call is not an error. Mirrors `onExport` of `frontend/app/pages/profile/index.vue`.
@MainActor
@Observable
package final class ExportViewModel {
    /// Upper bound of the CSV read into memory: far above any collection.
    private static let maxBytes = 256 * 1024 * 1024

    private let api: any APIProtocol
    private let directory: URL

    package init(api: any APIProtocol, directory: URL = FileManager.default.temporaryDirectory) {
        self.api = api
        self.directory = directory
    }

    package private(set) var isExporting = false
    /// The file to share; the share sheet is open while it is set.
    package private(set) var fileURL: URL?
    /// French message of the last failure, ready to show.
    package private(set) var error: String?

    package func export(now: Date = .now) async {
        guard !isExporting else { return }
        isExporting = true
        defer { isExporting = false }
        error = nil
        do {
            let body = try await api.export_collection(.init()).ok.body.csv
            let data = try await Data(collecting: body, upTo: Self.maxBytes)
            let url = directory.appending(path: Self.fileName(for: now))
            try data.write(to: url, options: .atomic)
            fileURL = url
        } catch {
            guard !APIError.isCancellation(error) else { return }
            self.error = APIError.read(error).message
        }
    }

    /// The share sheet closed, whatever the player chose. The file stays: another app may still
    /// be reading it. The system purges the temporary directory, and an export of the same day
    /// overwrites it.
    package func finishSharing() {
        fileURL = nil
    }

    package func dismissError() {
        error = nil
    }

    private static func fileName(for date: Date) -> String {
        "arcane-exchange-collection-\(Calendar.current.isoDay(date)).csv"
    }
}
