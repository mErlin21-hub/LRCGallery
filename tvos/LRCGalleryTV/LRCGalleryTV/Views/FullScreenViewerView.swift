import SwiftUI
import UIKit

struct FullScreenViewerView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss

    let session: ViewerSession

    @State private var photos: [PhotoSummary]
    @State private var originalPhotos: [PhotoSummary]
    @State private var nextCursor: String?
    @State private var currentIndex: Int
    @State private var isSlideshowPlaying: Bool
    @State private var isShuffled: Bool
    @State private var isTogglingShuffle: Bool = false
    @State private var showHUD: Bool = false

    @State private var displayImage: UIImage?
    @State private var isFullResLoaded: Bool = false
    @State private var currentDetail: PhotoDetail?
    @State private var toastMessage: String?
    @State private var slideshowCycle: Int = 0
    @State private var isLoadingMorePages: Bool = false

    @State private var kenBurnsScale: CGFloat = 1.0
    @State private var kenBurnsOffset: CGSize = .zero

    @FocusState private var isStageFocused: Bool

    init(session: ViewerSession) {
        self.session = session
        _photos = State(initialValue: session.photos)
        _originalPhotos = State(initialValue: session.originalPhotos.isEmpty ? session.photos : session.originalPhotos)
        _nextCursor = State(initialValue: session.nextCursor)
        _currentIndex = State(initialValue: session.initialIndex)
        _isSlideshowPlaying = State(initialValue: session.autoStartSlideshow)
        _isShuffled = State(initialValue: session.isShuffled)
    }

    private var currentPhoto: PhotoSummary? {
        guard photos.indices.contains(currentIndex) else { return nil }
        return photos[currentIndex]
    }

    var body: some View {
        GeometryReader { geo in
            ZStack {
                Color.black.ignoresSafeArea()

                // Dedicated focus target while HUD is hidden so Siri Remote commands always fire
                Color.clear
                    .contentShape(Rectangle())
                    .focusable(!showHUD)
                    .focused($isStageFocused)
                    .onTapGesture {
                        withAnimation(.easeInOut(duration: 0.2)) {
                            showHUD.toggle()
                        }
                    }

                if let photo = currentPhoto {
                    photoCanvas(photo: photo, size: geo.size)
                }

                if !showHUD, let photo = currentPhoto, model.settings.slideshowOverlay != .off {
                    cornerOverlay(photo: photo)
                }

                if let toastMessage {
                    VStack {
                        Text(toastMessage)
                            .font(.callout.weight(.semibold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 24)
                            .padding(.vertical, 12)
                            .background(.black.opacity(0.78), in: Capsule())
                            .padding(.top, 42)
                        Spacer()
                    }
                    .transition(.opacity)
                }

                if showHUD, let photo = currentPhoto {
                    hudOverlay(photo: photo)
                        .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
        }
        .ignoresSafeArea()
        .onMoveCommand { direction in
            switch direction {
            case .left:
                if !showHUD {
                    stepPhoto(by: -1)
                }
            case .right:
                if !showHUD {
                    stepPhoto(by: 1)
                }
            case .up:
                if !showHUD {
                    withAnimation(.easeInOut(duration: 0.2)) {
                        showHUD = true
                    }
                }
            case .down:
                if showHUD {
                    withAnimation(.easeInOut(duration: 0.2)) {
                        showHUD = false
                    }
                    isStageFocused = true
                }
            @unknown default:
                break
            }
        }
        .onPlayPauseCommand {
            toggleSlideshow()
        }
        .onExitCommand {
            if showHUD {
                withAnimation(.easeInOut(duration: 0.2)) {
                    showHUD = false
                }
                isStageFocused = true
            } else {
                dismiss()
            }
        }
        .onAppear {
            isStageFocused = !showHUD
            UIApplication.shared.isIdleTimerDisabled = isSlideshowPlaying
        }
        .onDisappear {
            UIApplication.shared.isIdleTimerDisabled = false
        }
        .onChange(of: showHUD) { _, visible in
            if !visible {
                isStageFocused = true
            }
        }
        .onChange(of: isSlideshowPlaying) { _, playing in
            UIApplication.shared.isIdleTimerDisabled = playing
        }
        .task(id: currentPhoto?.id) {
            await loadCurrentPhotoAndPrefetch()
        }
        .task(id: "\(isSlideshowPlaying)-\(currentIndex)-\(slideshowCycle)-\(model.settings.slideshowInterval.rawValue)") {
            guard isSlideshowPlaying, photos.count > 1 else { return }
            let seconds = model.settings.slideshowInterval.rawValue
            try? await Task.sleep(for: .seconds(seconds))
            guard !Task.isCancelled else { return }
            advanceSlideshow()
        }
    }

    @ViewBuilder
    private func photoCanvas(photo: PhotoSummary, size: CGSize) -> some View {
        let transition = model.settings.slideshowTransition
        if let displayImage {
            Group {
                if transition == .kenBurns {
                    Image(uiImage: displayImage)
                        .resizable()
                        .scaledToFill()
                        .scaleEffect(kenBurnsScale)
                        .offset(kenBurnsOffset)
                        .frame(width: size.width, height: size.height)
                        .clipped()
                } else {
                    Image(uiImage: displayImage)
                        .resizable()
                        .scaledToFit()
                        .frame(width: size.width, height: size.height)
                }
            }
            .id(photo.id)
            .transition(transition == .cut ? .identity : .opacity)
            .animation(
                transition == .cut ? nil : .easeInOut(duration: 0.75),
                value: photo.id
            )
            .onAppear {
                restartKenBurnsIfNeeded(for: photo.id, size: size)
            }
            .onChange(of: photo.id) { _, newID in
                restartKenBurnsIfNeeded(for: newID, size: size)
            }
        } else {
            ZStack {
                Color(hex: photo.dominantHex).opacity(0.28)
                ProgressView()
                    .tint(Color.studioAmber)
            }
            .frame(width: size.width, height: size.height)
        }
    }

    private func cornerOverlay(photo: PhotoSummary) -> some View {
        VStack {
            Spacer()
            HStack(alignment: .bottom) {
                VStack(alignment: .leading, spacing: 5) {
                    if let title = currentDetail?.title, !title.isEmpty {
                        Text(title)
                            .font(.headline)
                            .foregroundStyle(.white)
                    } else if let folder = currentDetail?.folderName, !folder.isEmpty {
                        Text(folder)
                            .font(.headline)
                            .foregroundStyle(.white)
                    }

                    HStack(spacing: 10) {
                        Text(currentDetail?.formattedDate ?? photo.capturedDate.formatted(date: .abbreviated, time: .omitted))
                        if let loc = currentDetail?.locationSummary {
                            Text("· \(loc)")
                        }
                        if model.settings.slideshowOverlay == .exif, let exif = currentDetail?.exifSummary {
                            Text("· \(exif)")
                        }
                    }
                    .font(.caption)
                    .foregroundStyle(.white.opacity(0.75))
                    .lineLimit(1)
                }
                .padding(.horizontal, 22)
                .padding(.vertical, 14)
                .background(.black.opacity(0.55), in: RoundedRectangle(cornerRadius: 14, style: .continuous))

                Spacer()

                if model.isFavorited(photo) {
                    Image(systemName: "heart.fill")
                        .font(.title3)
                        .foregroundStyle(Color.studioRose)
                        .padding(14)
                        .background(.black.opacity(0.55), in: Circle())
                }
            }
            .padding(.horizontal, 56)
            .padding(.bottom, 44)
        }
        .allowsHitTesting(false)
    }

    private func hudOverlay(photo: PhotoSummary) -> some View {
        VStack {
            Spacer()
            VStack(alignment: .leading, spacing: 18) {
                HStack(alignment: .top) {
                    VStack(alignment: .leading, spacing: 6) {
                        HStack(spacing: 12) {
                            Text(currentDetail?.title?.isEmpty == false ? currentDetail!.title! : (currentDetail?.filename ?? session.title))
                                .font(.title3.weight(.bold))
                                .foregroundStyle(.white)
                                .lineLimit(1)

                            if isFullResLoaded {
                                Text("4K")
                                    .font(.caption2.weight(.bold))
                                    .foregroundStyle(.black)
                                    .padding(.horizontal, 8)
                                    .padding(.vertical, 3)
                                    .background(Color.studioAmber, in: Capsule())
                            }
                        }

                        HStack(spacing: 12) {
                            Text(currentDetail?.formattedDate ?? photo.capturedDate.formatted(date: .abbreviated, time: .shortened))
                            if let folder = currentDetail?.folderName, !folder.isEmpty {
                                Text("· \(folder)")
                            }
                            if let loc = currentDetail?.locationSummary {
                                Text("· \(loc)")
                            }
                        }
                        .font(.callout)
                        .foregroundStyle(.white.opacity(0.8))

                        if let exif = currentDetail?.exifSummary {
                            Text(exif)
                                .font(.caption)
                                .foregroundStyle(.white.opacity(0.65))
                                .lineLimit(1)
                        }
                    }

                    Spacer()

                    HStack(spacing: 10) {
                        if isShuffled {
                            Image(systemName: "shuffle")
                                .font(.caption)
                                .foregroundStyle(Color.studioAmber)
                        }
                        Text("\(session.title) · \(currentIndex + 1) / \(photos.count)")
                            .font(.callout.monospacedDigit())
                            .foregroundStyle(.secondary)
                    }
                }

                HStack(spacing: 20) {
                    Button {
                        Task {
                            _ = await model.toggleFavorite(photoId: photo.id)
                        }
                    } label: {
                        Label(
                            model.isFavorited(photo) ? "Favorited" : "Favorite",
                            systemImage: model.isFavorited(photo) ? "heart.fill" : "heart"
                        )
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(model.isFavorited(photo) ? .studioRose : .studioSurfaceHi)

                    Button {
                        toggleSlideshow()
                    } label: {
                        Label(
                            isSlideshowPlaying ? "Pause Slideshow" : "Play Slideshow",
                            systemImage: isSlideshowPlaying ? "pause.fill" : "play.fill"
                        )
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(.studioAmber)

                    if isShuffled {
                        Button {
                            Task { await toggleShuffle() }
                        } label: {
                            Label("Shuffled", systemImage: "shuffle")
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(.studioAmber)
                        .disabled(isTogglingShuffle)
                    } else {
                        Button {
                            Task { await toggleShuffle() }
                        } label: {
                            Label("Shuffle", systemImage: "shuffle")
                        }
                        .buttonStyle(.bordered)
                        .disabled(isTogglingShuffle)
                    }

                    Button {
                        cycleTransitionStyle()
                    } label: {
                        Label(model.settings.slideshowTransition.shortLabel, systemImage: "sparkles.tv")
                    }
                    .buttonStyle(.bordered)

                    Button {
                        stepPhoto(by: -1)
                    } label: {
                        Image(systemName: "chevron.left")
                    }
                    .buttonStyle(.bordered)

                    Button {
                        stepPhoto(by: 1)
                    } label: {
                        Image(systemName: "chevron.right")
                    }
                    .buttonStyle(.bordered)

                    Spacer()

                    Button {
                        withAnimation(.easeInOut(duration: 0.2)) {
                            showHUD = false
                        }
                        isStageFocused = true
                    } label: {
                        Label("Hide Controls", systemImage: "chevron.down")
                    }
                    .buttonStyle(.bordered)

                    Button("Close") {
                        dismiss()
                    }
                    .buttonStyle(.bordered)
                }
            }
            .padding(.horizontal, 56)
            .padding(.vertical, 32)
            .background(
                LinearGradient(
                    colors: [.black.opacity(0.92), .black.opacity(0.80), .black.opacity(0.0)],
                    startPoint: .bottom,
                    endPoint: .top
                )
            )
        }
    }

    private func stepPhoto(by delta: Int) {
        guard !photos.isEmpty else { return }
        let next = (currentIndex + delta + photos.count) % photos.count
        currentIndex = next
        slideshowCycle += 1
    }

    private func advanceSlideshow() {
        guard !photos.isEmpty else { return }
        if isShuffled && currentIndex + 1 >= photos.count {
            if photos.count > 1 {
                let lastID = photos.last?.id
                var reshuffled = photos.shuffled()
                if reshuffled.first?.id == lastID, let altIdx = reshuffled.indices.dropFirst().randomElement() {
                    reshuffled.swapAt(0, altIdx)
                }
                photos = reshuffled
            }
            currentIndex = 0
        } else {
            currentIndex = (currentIndex + 1) % photos.count
        }
    }

    private func toggleSlideshow() {
        isSlideshowPlaying.toggle()
        let suffix = isShuffled ? " · Shuffled" : ""
        flashToast(isSlideshowPlaying ? "Playing 4K Slideshow · \(model.settings.slideshowInterval.label)\(suffix)" : "Slideshow Paused")
    }

    private func toggleShuffle() async {
        guard !isTogglingShuffle else { return }
        isTogglingShuffle = true
        defer { isTogglingShuffle = false }

        guard let current = currentPhoto else { return }

        if !isShuffled {
            var randomRest: [PhotoSummary] = []
            if let baseURL = model.settings.baseURL, let filter = session.filter,
               let page = try? await model.api.listPhotos(
                   baseURL: baseURL,
                   token: model.settings.deviceToken,
                   filter: filter,
                   cursor: nil,
                   limit: 300,
                   sort: "random"
               ) {
                randomRest = page.items.filter { $0.pickFlag != -1 && $0.id != current.id }
            }
            if randomRest.isEmpty {
                randomRest = photos.filter { $0.id != current.id }.shuffled()
            }
            photos = [current] + randomRest
            currentIndex = 0
            nextCursor = nil
            isShuffled = true
            slideshowCycle += 1
            flashToast("Shuffle On · \(session.title)")
        } else {
            let restored = originalPhotos.isEmpty ? photos : originalPhotos
            let targetIdx = restored.firstIndex(where: { $0.id == current.id }) ?? 0
            photos = restored
            currentIndex = targetIdx
            nextCursor = session.nextCursor
            isShuffled = false
            slideshowCycle += 1
            flashToast("Shuffle Off")
        }
    }

    private func cycleTransitionStyle() {
        let all = SlideshowTransition.allCases
        if let idx = all.firstIndex(of: model.settings.slideshowTransition) {
            model.settings.slideshowTransition = all[(idx + 1) % all.count]
            flashToast("Style: \(model.settings.slideshowTransition.label)")
        }
    }

    private func flashToast(_ text: String) {
        withAnimation { toastMessage = text }
        Task {
            try? await Task.sleep(for: .seconds(1.8))
            if toastMessage == text {
                withAnimation { toastMessage = nil }
            }
        }
    }

    private func restartKenBurnsIfNeeded(for photoID: Int, size: CGSize) {
        guard model.settings.slideshowTransition == .kenBurns else {
            kenBurnsScale = 1.0
            kenBurnsOffset = .zero
            return
        }
        let even = photoID % 2 == 0
        kenBurnsScale = 1.0
        kenBurnsOffset = CGSize(width: even ? -16 : 16, height: even ? -10 : 10)
        withAnimation(.linear(duration: Double(model.settings.slideshowInterval.rawValue))) {
            kenBurnsScale = 1.08
            kenBurnsOffset = CGSize(width: even ? 16 : -16, height: even ? 10 : -10)
        }
    }

    private func loadCurrentPhotoAndPrefetch() async {
        guard let photo = currentPhoto, let baseURL = model.settings.baseURL else { return }
        let token = model.settings.deviceToken
        isFullResLoaded = false
        currentDetail = nil

        // 1. Check cached full-res JPEG first for instant display
        let initialFullPath = photo.fullUrl
        if let initialFullPath,
           let fullURL = model.mediaURL(for: initialFullPath),
           let cachedFull = await ImagePipeline.shared.cachedImage(for: fullURL, tier: .full) {
            displayImage = cachedFull
            isFullResLoaded = true
        } else {
            // 2. Show 2048px view rendition immediately while full 4K downloads
            if let viewURL = model.mediaURL(for: photo.viewUrl) {
                if let cachedView = await ImagePipeline.shared.cachedImage(for: viewURL, tier: .thumb) {
                    displayImage = cachedView
                } else if let viewImg = await ImagePipeline.shared.load(url: viewURL, tier: .thumb, token: token),
                          !Task.isCancelled {
                    displayImage = viewImg
                }
            }
        }

        // 3. Fetch PhotoDetail (EXIF + fallback full_url on older servers)
        if let detail = try? await model.api.getPhoto(baseURL: baseURL, token: token, id: photo.id),
           !Task.isCancelled {
            currentDetail = detail
        }

        // 4. Upgrade to true 4K full_url JPEG
        let resolvedFullPath = currentDetail?.fullUrl ?? initialFullPath
        if !isFullResLoaded, let resolvedFullPath, let fullURL = model.mediaURL(for: resolvedFullPath) {
            if let fullImg = await ImagePipeline.shared.load(url: fullURL, tier: .full, token: token),
               !Task.isCancelled {
                displayImage = fullImg
                isFullResLoaded = true
            }
        }

        // 5. Prefetch next 2 photos in 4K
        if photos.count > 1 {
            var upcoming: [URL] = []
            for step in 1...2 {
                let idx = (currentIndex + step) % photos.count
                let p = photos[idx]
                let path = p.fullUrl ?? p.viewUrl
                if let url = model.mediaURL(for: path) {
                    upcoming.append(url)
                }
            }
            await ImagePipeline.shared.prefetch(urls: upcoming, tier: .full, token: token)
        }

        // 6. Auto-load next keyset page or fresh random batch when nearing end of filtered session
        if isShuffled {
            if currentIndex >= photos.count - 5, photos.count >= 50, let filter = session.filter, !isLoadingMorePages {
                isLoadingMorePages = true
                defer { isLoadingMorePages = false }
                if let page = try? await model.api.listPhotos(
                    baseURL: baseURL,
                    token: token,
                    filter: filter,
                    cursor: nil,
                    limit: 200,
                    sort: "random"
                ), !Task.isCancelled {
                    let existingIDs = Set(photos.map(\.id))
                    let more = page.items.filter { $0.pickFlag != -1 && !existingIDs.contains($0.id) }
                    photos.append(contentsOf: more)
                }
            }
        } else if currentIndex >= photos.count - 5, let cursor = nextCursor, let filter = session.filter, !isLoadingMorePages {
            isLoadingMorePages = true
            defer { isLoadingMorePages = false }
            if let page = try? await model.api.listPhotos(
                baseURL: baseURL,
                token: token,
                filter: filter,
                cursor: cursor,
                limit: 100,
                sort: model.settings.photoSort.rawValue
            ), !Task.isCancelled {
                let existingIDs = Set(photos.map(\.id))
                let more = page.items.filter { $0.pickFlag != -1 && !existingIDs.contains($0.id) }
                photos.append(contentsOf: more)
                nextCursor = page.nextCursor
            }
        }
    }
}
