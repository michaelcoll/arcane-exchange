import APIClient
import Foundation
import OpenAPIRuntime
import Testing

@testable import ArcaneExchangeCore

private let csv = "Binder Name,Name\r\n\"Deck, A\",Lightning Bolt\r\n"

private func csvOutput(_ text: String) -> Operations.export_collection.Output {
    .ok(.init(body: .csv(HTTPBody(text))))
}

/// A directory of its own, so tests never see each other's files.
private func makeDirectory() -> URL {
    let url = FileManager.default.temporaryDirectory.appending(path: "export-tests-\(UUID().uuidString)")
    try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    return url
}

private func localDate(_ year: Int, _ month: Int, _ day: Int, hour: Int = 12) -> Date {
    Calendar.current.date(from: DateComponents(year: year, month: month, day: day, hour: hour)) ?? .now
}

@MainActor
struct ExportViewModelTests {
    @Test func writesTheReceivedCSVToADatedFile() async throws {
        let api = FakeAPI()
        api.onExportCollection = { _ in csvOutput(csv) }
        let directory = makeDirectory()
        let model = ExportViewModel(api: api, directory: directory)

        await model.export(now: localDate(2026, 3, 7))

        let url = try #require(model.fileURL)
        #expect(url.lastPathComponent == "arcane-exchange-collection-2026-03-07.csv")
        #expect(try String(contentsOf: url, encoding: .utf8) == csv)
        #expect(model.error == nil)
        #expect(model.isExporting == false)
    }

    @Test func namesTheFileAfterTheLocalDate() async throws {
        let api = FakeAPI()
        api.onExportCollection = { _ in csvOutput(csv) }
        let model = ExportViewModel(api: api, directory: makeDirectory())

        await model.export(now: localDate(2026, 12, 31, hour: 23))

        #expect(try #require(model.fileURL).lastPathComponent == "arcane-exchange-collection-2026-12-31.csv")
    }

    @Test func translatesTheRefusalDuringAnImport() async {
        let api = FakeAPI()
        api.onExportCollection = { _ in throw APIError(code: "import_already_running", status: 409) }
        let model = ExportViewModel(api: api, directory: makeDirectory())

        await model.export()

        #expect(model.error == "Un import est déjà en cours.")
        #expect(model.fileURL == nil)
        #expect(model.isExporting == false)
    }

    @Test func aCancelledCallIsNotAnError() async {
        let api = FakeAPI()
        api.onExportCollection = { _ in throw CancellationError() }
        let model = ExportViewModel(api: api, directory: makeDirectory())

        await model.export()

        #expect(model.error == nil)
        #expect(model.fileURL == nil)
        #expect(model.isExporting == false)
    }

    @Test func canRetryAfterAnError() async throws {
        let api = FakeAPI()
        api.onExportCollection = { _ in throw APIError(code: "import_already_running", status: 409) }
        let model = ExportViewModel(api: api, directory: makeDirectory())
        await model.export()
        model.dismissError()
        #expect(model.error == nil)

        api.onExportCollection = { _ in csvOutput(csv) }
        await model.export()

        #expect(model.fileURL != nil)
        #expect(model.error == nil)
    }

    @Test func closingTheShareSheetForgetsTheFileButKeepsItOnDisk() async throws {
        let api = FakeAPI()
        api.onExportCollection = { _ in csvOutput(csv) }
        let model = ExportViewModel(api: api, directory: makeDirectory())
        await model.export()
        let url = try #require(model.fileURL)

        model.finishSharing()

        #expect(model.fileURL == nil)
        #expect(FileManager.default.fileExists(atPath: url.path))
        #expect(model.error == nil)
    }
}
