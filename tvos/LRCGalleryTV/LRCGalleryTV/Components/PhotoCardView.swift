import SwiftUI

struct PhotoCardView: View {
    @Environment(AppModel.self) private var model

    let photo: PhotoSummary
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            RemoteImageView(
                path: photo.thumbUrl,
                placeholderHex: photo.dominantHex,
                tier: .thumb,
                contentMode: .fill
            )
            .aspectRatio(3.0 / 2.0, contentMode: .fit)
            .overlay(alignment: .bottomTrailing) {
                if model.isFavorited(photo) || photo.rating > 0 {
                    HStack(spacing: 6) {
                        if model.isFavorited(photo) {
                            Image(systemName: "heart.fill")
                                .font(.caption2)
                                .foregroundStyle(Color.studioRose)
                        }
                        if photo.rating > 0 {
                            HStack(spacing: 3) {
                                Image(systemName: "star.fill")
                                    .font(.caption2)
                                Text("\(photo.rating)")
                                    .font(.caption2.weight(.semibold))
                            }
                            .foregroundStyle(Color.studioAmber)
                        }
                    }
                    .padding(.horizontal, 9)
                    .padding(.vertical, 4)
                    .background(.black.opacity(0.65), in: Capsule())
                    .padding(10)
                }
            }
            .clipped()
        }
        .buttonStyle(.card)
    }
}
