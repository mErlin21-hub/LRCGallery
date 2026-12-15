import SwiftUI

@main
struct LRCGalleryTVApp: App {
    @State private var model = AppModel()

    var body: some Scene {
        WindowGroup {
            Group {
                switch model.connectionState {
                case .connected:
                    MainTabView()
                default:
                    OnboardingView()
                }
            }
            .environment(model)
            .preferredColorScheme(.dark)
            .tint(.studioAmber)
            .task {
                await model.bootstrapIfConfigured()
            }
        }
    }
}
