import SwiftUI

struct HomeView: View {
    @Environment(AppModel.self) private var model

    let onBrowsePhotos: () -> Void

    @State private var shuffledHeroPhotos: [PhotoSummary] = []
    @State private var heroIndex: Int = 0

    private var heroPool: [PhotoSummary] {
        let base = !model.homeFiveStars.isEmpty
            ? model.homeFiveStars
            : (!model.homeFavorites.isEmpty ? model.homeFavorites : model.homeRecent)
        let landscape = base.filter { $0.aspectRatio >= 1.15 }
        return landscape.count >= 2 ? landscape : base
    }

    private var heroPhoto: PhotoSummary? {
        if shuffledHeroPhotos.indices.contains(heroIndex) {
            return shuffledHeroPhotos[heroIndex]
        }
        return heroPool.first
    }

    var body: some View {
        NavigationStack {
            ScrollView(.vertical) {
                VStack(alignment: .leading, spacing: 28) {
                    heroSection

                    if !model.folders.isEmpty {
                        eventsShelf(title: "Recent Events", folders: Array(model.folders.prefix(12)))
                    }

                    if !model.homeFavorites.isEmpty {
                        photoShelf(
                            title: "Favorites",
                            photos: model.homeFavorites,
                            filter: PhotoFilter(favOnly: true)
                        )
                    }

                    if !model.homeFiveStars.isEmpty {
                        photoShelf(
                            title: "5 Stars",
                            photos: model.homeFiveStars,
                            filter: PhotoFilter(minRating: 5)
                        )
                    }

                    if !model.homeRecent.isEmpty {
                        photoShelf(
                            title: "Recently Added",
                            photos: model.homeRecent,
                            filter: PhotoFilter()
                        )
                    }
                }
                .padding(.bottom, 56)
            }
            .background(Color.studioBg.ignoresSafeArea())
            .navigationDestination(for: FolderItem.self) { folder in
                EventDetailView(folder: folder)
            }
            .task(id: heroPool.map(\.id)) {
                shuffledHeroPhotos = heroPool.shuffled()
                heroIndex = 0
            }
            .task(id: "\(shuffledHeroPhotos.count)-\(model.activeViewer == nil)") {
                guard model.activeViewer == nil, shuffledHeroPhotos.count > 1 else { return }
                while !Task.isCancelled {
                    try? await Task.sleep(for: .seconds(12))
                    guard !Task.isCancelled else { return }
                    withAnimation(.easeInOut(duration: 1.0)) {
                        if heroIndex + 1 >= shuffledHeroPhotos.count {
                            let lastID = shuffledHeroPhotos.last?.id
                            var reshuffled = heroPool.shuffled()
                            if reshuffled.first?.id == lastID, let altIdx = reshuffled.indices.dropFirst().randomElement() {
                                reshuffled.swapAt(0, altIdx)
                            }
                            shuffledHeroPhotos = reshuffled
                            heroIndex = 0
                        } else {
                            heroIndex += 1
                        }
                    }
                }
            }
        }
    }

    private var heroSection: some View {
        Color.studioSurface
            .frame(maxWidth: .infinity)
            .frame(height: 400)
            .overlay {
                if let hero = heroPhoto {
                    RemoteImageView(
                        path: hero.viewUrl,
                        placeholderHex: hero.dominantHex,
                        tier: .thumb,
                        contentMode: .fill
                    )
                    .id(hero.id)
                    .transition(.opacity)
                }
            }
            .overlay {
                LinearGradient(
                    colors: [
                        Color.studioBg.opacity(0.92),
                        Color.studioBg.opacity(0.50),
                        .clear
                    ],
                    startPoint: .leading,
                    endPoint: .trailing
                )
            }
            .overlay {
                LinearGradient(
                    colors: [Color.studioBg, Color.studioBg.opacity(0.35), .clear],
                    startPoint: .bottom,
                    endPoint: .top
                )
            }
            .overlay(alignment: .bottomLeading) {
                VStack(alignment: .leading, spacing: 14) {
                    HStack(spacing: 10) {
                        Image(systemName: "camera.aperture")
                            .foregroundStyle(Color.studioAmber)
                        Text("LRCGALLERY 4K")
                            .font(.caption.weight(.bold))
                            .tracking(2)
                            .foregroundStyle(Color.studioAmber)
                    }

                    Text(heroHeadline)
                        .font(.system(size: 46, weight: .bold, design: .rounded))
                        .foregroundStyle(.white)
                        .lineLimit(2)

                    Text("\(model.totalPhotos.formatted()) curated photos · Ready for 4K playback")
                        .font(.title3)
                        .foregroundStyle(.white.opacity(0.78))

                    HStack(spacing: 22) {
                        Button {
                            let pool = !model.homeFiveStars.isEmpty
                                ? model.homeFiveStars
                                : (!model.homeFavorites.isEmpty ? model.homeFavorites : model.homeRecent)
                            let filter = !model.homeFiveStars.isEmpty
                                ? PhotoFilter(minRating: 5)
                                : (!model.homeFavorites.isEmpty ? PhotoFilter(favOnly: true) : PhotoFilter())
                            model.openViewer(
                                title: !model.homeFiveStars.isEmpty ? "5 Stars" : "Featured",
                                photos: pool,
                                startIndex: 0,
                                autoStartSlideshow: true,
                                filter: filter
                            )
                        } label: {
                            Label(
                                !model.homeFiveStars.isEmpty ? "Play 5★ Slideshow" : "Play 4K Slideshow",
                                systemImage: "play.fill"
                            )
                            .padding(.horizontal, 12)
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(.studioAmber)
                        .disabled(model.homeRecent.isEmpty)

                        Button {
                            Task {
                                await model.startShuffledSlideshow(
                                    title: "Shuffle All",
                                    filter: PhotoFilter(),
                                    fallbackPhotos: model.homeRecent
                                )
                            }
                        } label: {
                            Label("Shuffle All", systemImage: "shuffle")
                        }
                        .buttonStyle(.bordered)
                        .disabled(model.homeRecent.isEmpty || model.isStartingShuffle)

                        Button {
                            onBrowsePhotos()
                        } label: {
                            Label("Browse Catalog", systemImage: "square.grid.3x3.fill")
                        }
                        .buttonStyle(.bordered)
                    }
                    .padding(.top, 4)
                }
                .padding(.horizontal, 48)
                .padding(.bottom, 28)
            }
            .clipped()
            .focusSection()
    }

    private var heroHeadline: String {
        if !model.homeFiveStars.isEmpty || !model.homeFavorites.isEmpty {
            return "Featured Moments"
        }
        return "Your Lightroom Library"
    }

    private func eventsShelf(title: String, folders: [FolderItem]) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(title)
                .font(.title2.weight(.bold))
                .foregroundStyle(.white)
                .padding(.horizontal, 48)

            ScrollView(.horizontal) {
                LazyHStack(spacing: 22) {
                    ForEach(folders) { folder in
                        NavigationLink(value: folder) {
                            EventCardSurface(folder: folder, width: 380)
                        }
                        .buttonStyle(.card)
                    }
                }
                .padding(.horizontal, 48)
                .padding(.vertical, 16)
            }
            .scrollClipDisabled()
        }
        .focusSection()
    }

    private func photoShelf(title: String, photos: [PhotoSummary], filter: PhotoFilter) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Text(title)
                    .font(.title2.weight(.bold))
                    .foregroundStyle(.white)

                Spacer()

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
                        .font(.callout.weight(.semibold))
                }
                .buttonStyle(.bordered)
                .disabled(photos.isEmpty || model.isStartingShuffle)

                Button {
                    model.openViewer(
                        title: title,
                        photos: photos,
                        startIndex: 0,
                        autoStartSlideshow: true,
                        filter: filter
                    )
                } label: {
                    Label("Play Slideshow", systemImage: "play.fill")
                        .font(.callout.weight(.semibold))
                }
                .buttonStyle(.bordered)
            }
            .padding(.horizontal, 48)

            ScrollView(.horizontal) {
                LazyHStack(spacing: 22) {
                    ForEach(Array(photos.enumerated()), id: \.element.id) { index, photo in
                        PhotoCardView(photo: photo, width: 300) {
                            model.openViewer(
                                title: title,
                                photos: photos,
                                startIndex: index,
                                autoStartSlideshow: false,
                                filter: filter
                            )
                        }
                    }
                }
                .padding(.horizontal, 48)
                .padding(.vertical, 16)
            }
            .scrollClipDisabled()
        }
        .focusSection()
    }
}
