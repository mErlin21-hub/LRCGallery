import SwiftUI

struct PhotoCardView: View {
    @Environment(AppModel.self) private var model

    let photo: PhotoSummary
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            ZStack(alignment: .bottomTrailing) {
                RemoteImageView(
                    path: photo.thumbUrl,
                    placeholderHex: photo.dominantHex,
                    tier: .thumb,
                    contentMode: .fill
                )
                .frame(maxWidth: .infinity)
                .aspectRatio(3.0 / 2.0, contentMode: .fit)
                .clipped()

                if model.isFavorited(photo) || photo.rating > 0 {
                    HStack(spacing: 8) {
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
                    .padding(.horizontal, 10)
                    .padding(.vertical, 5)
                    .background(.black.opacity(0.62), in: Capsule())
                    .padding(12)
                }
            }
        }
        .buttonStyle(.card)
    }
}
