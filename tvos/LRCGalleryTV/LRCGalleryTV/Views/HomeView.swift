import SwiftUI

struct HomeView: View {
    @Environment(AppModel.self) private var model

    let onBrowsePhotos: () -> Void

    private var heroPhoto: PhotoSummary? {
        model.homeFiveStars.first ?? model.homeFavorites.first ?? model.homeRecent.first
    }

    var body: some View {
        NavigationStack {
            ScrollView(.vertical) {
                VStack(alignment: .leading, spacing: 52) {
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
                .padding(.bottom, 70)
            }
            .background(Color.studioBg.ignoresSafeArea())
            .navigationDestination(for: FolderItem.self) { folder in
                EventDetailView(folder: folder)
            }
        }
    }

    private var heroSection: some View {
        ZStack(alignment: .bottomLeading) {
            Group {
                if let hero = heroPhoto {
                    RemoteImageView(
                        path: hero.viewUrl,
                        placeholderHex: hero.dominantHex,
                        tier: .thumb,
                        contentMode: .fill
                    )
                } else {
                    Color.studioSurface
                }
            }
            .frame(maxWidth: .infinity)
            .frame(height: 540)
            .clipped()

            LinearGradient(
                colors: [
                    Color.studioBg.opacity(0.92),
                    Color.studioBg.opacity(0.50),
                    .clear
                ],
                startPoint: .leading,
                endPoint: .trailing
            )

            LinearGradient(
                colors: [Color.studioBg, Color.studioBg.opacity(0.35), .clear],
                startPoint: .bottom,
                endPoint: .top
            )

            VStack(alignment: .leading, spacing: 18) {
                HStack(spacing: 10) {
                    Image(systemName: "camera.aperture")
                        .foregroundStyle(Color.studioAmber)
                    Text("LRCGALLERY 4K")
                        .font(.caption.weight(.bold))
                        .tracking(2)
                        .foregroundStyle(Color.studioAmber)
                }

                Text(heroHeadline)
                    .font(.system(size: 52, weight: .bold, design: .rounded))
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
                        Label("Play 4K Slideshow", systemImage: "play.fill")
                            .padding(.horizontal, 12)
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(.studioAmber)
                    .disabled(model.homeRecent.isEmpty)

                    Button {
                        onBrowsePhotos()
                    } label: {
                        Label("Browse Catalog", systemImage: "square.grid.3x3.fill")
                    }
                    .buttonStyle(.bordered)
                }
                .padding(.top, 6)
            }
            .padding(.horizontal, 80)
            .padding(.bottom, 52)
        }
        .focusSection()
    }

    private var heroHeadline: String {
        if let latest = model.folders.first {
            return latest.name
        }
        return "Your Lightroom Library"
    }

    private func eventsShelf(title: String, folders: [FolderItem]) -> some View {
        VStack(alignment: .leading, spacing: 20) {
            Text(title)
                .font(.title2.weight(.bold))
                .foregroundStyle(.white)
                .padding(.horizontal, 80)

            ScrollView(.horizontal) {
                LazyHStack(spacing: 34) {
                    ForEach(folders) { folder in
                        NavigationLink(value: folder) {
                            EventCardSurface(folder: folder, width: 420)
                        }
                        .buttonStyle(.card)
                    }
                }
                .padding(.horizontal, 80)
                .padding(.vertical, 24)
            }
        }
        .focusSection()
    }

    private func photoShelf(title: String, photos: [PhotoSummary], filter: PhotoFilter) -> some View {
        VStack(alignment: .leading, spacing: 20) {
            HStack {
                Text(title)
                    .font(.title2.weight(.bold))
                    .foregroundStyle(.white)

                Spacer()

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
            .padding(.horizontal, 80)

            ScrollView(.horizontal) {
                LazyHStack(spacing: 30) {
                    ForEach(Array(photos.enumerated()), id: \.element.id) { index, photo in
                        PhotoCardView(photo: photo) {
                            model.openViewer(
                                title: title,
                                photos: photos,
                                startIndex: index,
                                autoStartSlideshow: false,
                                filter: filter
                            )
                        }
                        .frame(width: 330)
                    }
                }
                .padding(.horizontal, 80)
                .padding(.vertical, 24)
            }
        }
        .focusSection()
    }
}
