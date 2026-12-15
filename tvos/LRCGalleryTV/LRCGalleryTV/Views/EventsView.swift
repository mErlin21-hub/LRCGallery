import SwiftUI

struct EventsView: View {
    @Environment(AppModel.self) private var model
    @State private var selectedYear: Int? = nil

    private var years: [Int] {
        let allYears = Set(model.folders.compactMap { $0.year }.filter { $0 > 0 })
        return allYears.sorted(by: >)
    }

    private var filteredFolders: [FolderItem] {
        guard let selectedYear else { return model.folders }
        return model.folders.filter { $0.year == selectedYear }
    }

    private let columns = [
        GridItem(.flexible(), spacing: 24),
        GridItem(.flexible(), spacing: 24),
        GridItem(.flexible(), spacing: 24),
        GridItem(.flexible(), spacing: 24),
    ]

    var body: some View {
        NavigationStack {
            ScrollView(.vertical) {
                VStack(alignment: .leading, spacing: 24) {
                    HStack {
                        Text("Events")
                            .font(.largeTitle.weight(.bold))
                            .foregroundStyle(.white)
                        Spacer()
                        Text("\(filteredFolders.count) events")
                            .font(.callout)
                            .foregroundStyle(.secondary)
                    }
                    .padding(.horizontal, 48)
                    .padding(.top, 18)

                    if !years.isEmpty {
                        ScrollView(.horizontal) {
                            HStack(spacing: 16) {
                                yearPill(label: "All Years", year: nil)
                                ForEach(years, id: \.self) { yr in
                                    yearPill(label: String(yr), year: yr)
                                }
                            }
                            .padding(.horizontal, 48)
                            .padding(.vertical, 8)
                        }
                        .focusSection()
                    }

                    if filteredFolders.isEmpty {
                        ContentUnavailableView(
                            "No Events Found",
                            systemImage: "photo.stack",
                            description: Text("Sync folders from Lightroom Classic to browse events here.")
                        )
                        .padding(.top, 80)
                    } else {
                        LazyVGrid(columns: columns, spacing: 28) {
                            ForEach(filteredFolders) { folder in
                                NavigationLink(value: folder) {
                                    EventCardSurface(folder: folder)
                                }
                                .buttonStyle(.card)
                            }
                        }
                        .padding(.horizontal, 48)
                        .padding(.bottom, 56)
                    }
                }
            }
            .background(Color.studioBg.ignoresSafeArea())
            .navigationDestination(for: FolderItem.self) { folder in
                EventDetailView(folder: folder)
            }
        }
    }

    @ViewBuilder
    private func yearPill(label: String, year: Int?) -> some View {
        let active = selectedYear == year
        if active {
            Button(label) {
                selectedYear = year
            }
            .buttonStyle(.borderedProminent)
            .tint(.studioAmber)
        } else {
            Button(label) {
                selectedYear = year
            }
            .buttonStyle(.bordered)
        }
    }
}

struct EventDetailView: View {
    let folder: FolderItem

    var body: some View {
        PaginatedPhotoGridView(
            title: folder.name,
            subtitle: folder.year.map { "\($0) · \(folder.photoCount) photos" } ?? "\(folder.photoCount) photos",
            filter: PhotoFilter(folderId: folder.id)
        )
    }
}
