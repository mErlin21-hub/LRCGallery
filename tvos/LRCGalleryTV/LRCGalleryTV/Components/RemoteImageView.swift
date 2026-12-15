import SwiftUI
import UIKit

struct RemoteImageView: View {
    @Environment(AppModel.self) private var model

    let path: String?
    let placeholderHex: String
    let tier: ImageTierKind
    let contentMode: ContentMode

    @State private var image: UIImage?

    init(
        path: String?,
        placeholderHex: String = "#141419",
        tier: ImageTierKind = .thumb,
        contentMode: ContentMode = .fill
    ) {
        self.path = path
        self.placeholderHex = placeholderHex
        self.tier = tier
        self.contentMode = contentMode
    }

    var body: some View {
        Color(hex: placeholderHex)
            .overlay {
                if let image {
                    Image(uiImage: image)
                        .resizable()
                        .aspectRatio(contentMode: contentMode)
                        .transition(.opacity.animation(.easeOut(duration: 0.2)))
                }
            }
            .clipped()
            .task(id: path) {
                image = nil
                guard let path, let url = model.mediaURL(for: path) else { return }
                if let cached = await ImagePipeline.shared.cachedImage(for: url, tier: tier) {
                    image = cached
                    return
                }
                let loaded = await ImagePipeline.shared.load(
                    url: url,
                    tier: tier,
                    token: model.settings.deviceToken
                )
                if !Task.isCancelled {
                    image = loaded
                }
            }
    }
}
