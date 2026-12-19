import APIClient
import ArcaneExchangeCore
import SwiftUI
import UIKit

/// "Exporter vers ManaBox" row of Réglages: fetches the collection CSV, then opens the system
/// share sheet on it.
struct ExportRow: View {
    @State private var model: ExportViewModel

    init(api: any APIProtocol) {
        _model = State(initialValue: ExportViewModel(api: api))
    }

    var body: some View {
        Button {
            Task { await model.export() }
        } label: {
            HStack(spacing: 12) {
                Label("Exporter vers ManaBox", systemImage: "square.and.arrow.up")
                    .foregroundStyle(.primary)
                Spacer(minLength: 8)
                if model.isExporting {
                    ProgressView()
                }
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .disabled(model.isExporting)
        .sheet(
            isPresented: Binding(
                get: { model.fileURL != nil },
                set: { isPresented in
                    if !isPresented {
                        model.finishSharing()
                    }
                }
            )
        ) {
            if let url = model.fileURL {
                ActivityView(url: url)
                    .presentationDetents([.medium, .large])
                    .ignoresSafeArea()
            }
        }
        .alert(
            "Export impossible",
            isPresented: Binding(
                get: { model.error != nil },
                set: { isPresented in
                    if !isPresented {
                        model.dismissError()
                    }
                }
            ),
            presenting: model.error,
            actions: { _ in Button("OK", role: .cancel) {} },
            message: { Text($0) }
        )
    }
}

/// The system share sheet, which SwiftUI's `ShareLink` cannot present from code.
private struct ActivityView: UIViewControllerRepresentable {
    let url: URL

    func makeUIViewController(context _: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: [url], applicationActivities: nil)
    }

    func updateUIViewController(_: UIActivityViewController, context _: Context) {}
}
