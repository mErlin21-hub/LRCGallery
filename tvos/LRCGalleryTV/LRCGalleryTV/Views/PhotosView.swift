import SwiftUI

struct PhotosView: View {
    enum QuickFilter: String, CaseIterable, Identifiable {
        case all = "All"
        case favorites = "Favorites"
        case fiveStars = "5 Stars"
        case fourPlus = "4+ Stars"
        case picked = "Picked"

        var id: String { rawValue }

        var photoFilter: PhotoFilter {
            switch self {
            case .all: return PhotoFilter()
            case .favorites: return PhotoFilter(favOnly: true)
            case .fiveStars: return PhotoFilter(minRating: 5)
            case .fourPlus: return PhotoFilter(minRating: 4)
            case .picked: return PhotoFilter(pickFlag: 1)
            }
        }
    }

    @State private var selectedFilter: QuickFilter = .all

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                ScrollView(.horizontal) {
                    HStack(spacing: 16) {
                        ForEach(QuickFilter.allCases) { item in
                            if selectedFilter == item {
                                Button(item.rawValue) { selectedFilter = item }
                                    .buttonStyle(.borderedProminent)
                                    .tint(.studioAmber)
                            } else {
                                Button(item.rawValue) { selectedFilter = item }
                                    .buttonStyle(.bordered)
                            }
                        }
                    }
                    .padding(.horizontal, 48)
                    .padding(.top, 14)
                    .padding(.bottom, 8)
                }
                .focusSection()

                PaginatedPhotoGridView(
                    title: selectedFilter == .all ? "All Photos" : selectedFilter.rawValue,
                    subtitle: nil,
                    filter: selectedFilter.photoFilter
                )
            }
            .background(Color.studioBg.ignoresSafeArea())
        }
    }
}

struct PaginatedPhotoGridView: View {
    @Environment(AppModel.self) private var model

    let title: String
    let subtitle: String?
    let filter: PhotoFilter

    @State private var photos: [PhotoSummary] = []
    @State private var nextCursor: String? = nil
    @State private var isLoading = false
    @State private var isLoadingMore = false
    @State private var errorMessage: String? = nil

    private let columns = [
        GridItem(.flexible(), spacing: 18),
        GridItem(.flexible(), spacing: 18),
        GridItem(.flexible(), spacing: 18),
        GridItem(.flexible(), spacing: 18),
        GridItem(.flexible(), spacing: 18),
        GridItem(.flexible(), spacing: 18),
    ]

    var body: some View {
        ScrollView(.vertical) {
            VStack(alignment: .leading, spacing: 20) {
                HStack(alignment: .center, spacing: 24) {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(title)
                            .font(.largeTitle.weight(.bold))
                            .foregroundStyle(.white)
                        if let subtitle {
                            Text(subtitle)
                                .font(.callout)
                                .foregroundStyle(.secondary)
                        } else if !photos.isEmpty {
                            Text("\(photos.count)\(nextCursor == nil ? "" : "+") photos loaded")
                                .font(.callout)
                                .foregroundStyle(.secondary)
                        }
                    }

                    Spacer()

                    Button {
                        let all = PhotoSortOrder.allCases
                        if let idx = all.firstIndex(of: model.settings.photoSort) {
                            model.settings.photoSort = all[(idx + 1) % all.count]
                        }
                    } label: {
                        Label(model.settings.photoSort.shortLabel, systemImage: "arrow.up.arrow.down")
                    }
                    .buttonStyle(.bordered)

                    Button {
                        Task {
                            await model.startShuffledSlideshow(
                                title: title,
                                filter: filter,
                                fallbackPhotos: photos
                            )
                        }
                    } label: {
                        Label("Shuffle", systemImage: "shuffle")
                    }
                    .buttonStyle(.bordered)
                    .disabled(photos.isEmpty || model.isStartingShuffle)

                    Button {
                        model.openViewer(
                            title: title,
                            photos: photos,
                            startIndex: 0,
                            autoStartSlideshow: true,
                            filter: filter,
                            nextCursor: nextCursor
                        )
                    } label: {
                        Label("Play 4K Slideshow", systemImage: "play.fill")
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(.studioAmber)
                    .disabled(photos.isEmpty)
                }
                .padding(.horizontal, 48)
                .padding(.top, 14)
                .focusSection()

                if isLoading && photos.isEmpty {
                    ProgressView("Loading photos...")
                        .frame(maxWidth: .infinity)
                        .padding(.top, 90)
                } else if let errorMessage, photos.isEmpty {
                    ContentUnavailableView(
                        "Failed to Load Photos",
                        systemImage: "wifi.exclamationmark",
                        description: Text(errorMessage)
                    )
                    .padding(.top, 70)
                } else if photos.isEmpty {
                    ContentUnavailableView(
                        "No Matching Photos",
                        systemImage: "photo.on.rectangle.angled",
                        description: Text("Try another filter or search query.")
                    )
                    .padding(.top, 70)
                } else {
                    LazyVGrid(columns: columns, spacing: 20) {
                        ForEach(Array(photos.enumerated()), id: \.element.id) { index, photo in
                            PhotoCardView(photo: photo) {
                                model.openViewer(
                                    title: title,
                                    photos: photos,
                                    startIndex: index,
                                    autoStartSlideshow: false,
                                    filter: filter,
                                    nextCursor: nextCursor
                                )
                            }
                            .onAppear {
                                if index >= photos.count - 15 {
                                    Task { await loadMore() }
                                }
                            }
                        }
                    }
                    .padding(.horizontal, 48)

                    if isLoadingMore {
                        ProgressView()
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 30)
                    }
                }
            }
            .padding(.bottom, 70)
        }
        .background(Color.studioBg.ignoresSafeArea())
        .task(id: "\(filter)-\(model.settings.photoSort.rawValue)") {
            await loadInitial()
        }
    }

    private func loadInitial() async {
        guard let baseURL = model.settings.baseURL else { return }
        isLoading = true
        errorMessage = nil
        photos = []
        nextCursor = nil
        defer { isLoading = false }

        do {
            let page = try await model.api.listPhotos(
                baseURL: baseURL,
                token: model.settings.deviceToken,
                filter: filter,
                cursor: nil,
                limit: 100,
                sort: model.settings.photoSort.rawValue
            )
            if !Task.isCancelled {
                photos = page.items.filter { $0.pickFlag != -1 }
                nextCursor = page.nextCursor
            }
        } catch {
            if !Task.isCancelled {
                errorMessage = error.localizedDescription
            }
        }
    }

    private func loadMore() async {
        guard !isLoadingMore, let cursor = nextCursor, let baseURL = model.settings.baseURL else {
            return
        }
        isLoadingMore = true
        defer { isLoadingMore = false }

        do {
            let page = try await model.api.listPhotos(
                baseURL: baseURL,
                token: model.settings.deviceToken,
                filter: filter,
                cursor: cursor,
                limit: 100,
                sort: model.settings.photoSort.rawValue
            )
            let visible = page.items.filter { $0.pickFlag != -1 }
            let existingIDs = Set(photos.map(\.id))
            photos.append(contentsOf: visible.filter { !existingIDs.contains($0.id) })
            nextCursor = page.nextCursor
        } catch {
            // Leave existing photos intact if pagination fails transiently
        }
    }
}
