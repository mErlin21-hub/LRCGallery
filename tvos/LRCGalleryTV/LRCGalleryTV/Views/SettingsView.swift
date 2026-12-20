import SwiftUI

struct SettingsView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var settings = model.settings

        NavigationStack {
            Form {
                Section("Server Connection") {
                    LabeledContent("Server URL") {
                        Text(model.settings.serverURLString.isEmpty ? "Not configured" : model.settings.serverURLString)
                            .foregroundStyle(.secondary)
                    }
                    LabeledContent("Library Size") {
                        Text("\(model.totalPhotos.formatted()) photos")
                    }
                    if let user = model.currentUser {
                        LabeledContent("Paired Account") {
                            Text("\(user.displayName) (\(user.role))")
                        }
                    } else {
                        LabeledContent("Authentication") {
                            Text(model.authEnforced ? "Paired" : "Open LAN Access")
                                .foregroundStyle(.secondary)
                        }
                    }

                    Button {
                        Task { await model.loadCatalog() }
                    } label: {
                        Label("Refresh Catalog", systemImage: "arrow.clockwise")
                    }

                    Button(role: .destructive) {
                        Task {
                            await ImagePipeline.shared.clearCaches()
                            model.disconnect()
                        }
                    } label: {
                        Label("Change Server / Disconnect", systemImage: "rectangle.portrait.and.arrow.right")
                    }
                }

                Section("Browsing") {
                    Picker("Photo Sort Order", selection: $settings.photoSort) {
                        ForEach(PhotoSortOrder.allCases) { sort in
                            Text(sort.label).tag(sort)
                        }
                    }
                }

                Section("4K Slideshow") {
                    Picker("Slide Interval", selection: $settings.slideshowInterval) {
                        ForEach(SlideshowInterval.allCases) { interval in
                            Text(interval.label).tag(interval)
                        }
                    }

                    Picker("Transition Style", selection: $settings.slideshowTransition) {
                        ForEach(SlideshowTransition.allCases) { style in
                            Text(style.label).tag(style)
                        }
                    }

                    Picker("Playback Order", selection: $settings.slideshowOrder) {
                        ForEach(SlideshowOrder.allCases) { order in
                            Text(order.label).tag(order)
                        }
                    }

                    Picker("Photo Info Overlay", selection: $settings.slideshowOverlay) {
                        ForEach(SlideshowOverlay.allCases) { overlay in
                            Text(overlay.label).tag(overlay)
                        }
                    }
                }

                Section("About LRCGallery TV") {
                    LabeledContent("App Version") {
                        Text("0.1.0")
                            .foregroundStyle(.secondary)
                    }
                    LabeledContent("Server Version") {
                        Text(model.serverVersion.isEmpty ? "Unknown" : model.serverVersion)
                            .foregroundStyle(.secondary)
                    }
                    LabeledContent("Curation Mode") {
                        Text("Read-only + Favorite Heart (♥)")
                            .foregroundStyle(.secondary)
                    }
                }
            }
            .background(Color.studioBg.ignoresSafeArea())
        }
    }
}
