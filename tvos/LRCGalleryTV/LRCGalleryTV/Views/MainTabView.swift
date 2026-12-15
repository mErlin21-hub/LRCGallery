import SwiftUI

struct MainTabView: View {
    @Environment(AppModel.self) private var model

    enum Tab: Hashable {
        case home
        case events
        case photos
        case explore
        case settings
    }

    @State private var selectedTab: Tab = .home

    var body: some View {
        @Bindable var bindableModel = model

        TabView(selection: $selectedTab) {
            HomeView(onBrowsePhotos: { selectedTab = .photos })
                .tabItem {
                    Label("Home", systemImage: "house.fill")
                }
                .tag(Tab.home)

            EventsView()
                .tabItem {
                    Label("Events", systemImage: "photo.stack.fill")
                }
                .tag(Tab.events)

            PhotosView()
                .tabItem {
                    Label("Photos", systemImage: "square.grid.3x3.fill")
                }
                .tag(Tab.photos)

            CollectionsSearchView()
                .tabItem {
                    Label("Search", systemImage: "magnifyingglass")
                }
                .tag(Tab.explore)

            SettingsView()
                .tabItem {
                    Label("Settings", systemImage: "gearshape.fill")
                }
                .tag(Tab.settings)
        }
        .background(Color.studioBg.ignoresSafeArea())
        .fullScreenCover(item: $bindableModel.activeViewer) { session in
            FullScreenViewerView(session: session)
        }
    }
}
