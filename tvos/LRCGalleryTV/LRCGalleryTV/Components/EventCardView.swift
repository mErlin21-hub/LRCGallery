import SwiftUI

struct EventCardSurface: View {
    let folder: FolderItem
    var width: CGFloat? = nil

    var body: some View {
        RemoteImageView(
            path: folder.coverThumbUrl,
            placeholderHex: "#181820",
            tier: .thumb,
            contentMode: .fill
        )
        .frame(width: width)
        .aspectRatio(16.0 / 9.0, contentMode: .fit)
        .overlay {
            LinearGradient(
                colors: [.clear, .black.opacity(0.35), .black.opacity(0.88)],
                startPoint: .top,
                endPoint: .bottom
            )
        }
        .overlay(alignment: .bottomLeading) {
            VStack(alignment: .leading, spacing: 5) {
                if let year = folder.year, year > 0 {
                    Text(String(year))
                        .font(.caption2.weight(.bold))
                        .foregroundStyle(Color.studioAmber)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 3)
                        .background(.black.opacity(0.65), in: Capsule())
                }

                Text(folder.name)
                    .font(.headline)
                    .foregroundStyle(.white)
                    .lineLimit(2)

                Text("\(folder.photoCount) photos")
                    .font(.caption)
                    .foregroundStyle(.white.opacity(0.75))
            }
            .padding(18)
        }
        .clipped()
    }
}

struct EventCardView: View {
    let folder: FolderItem
    var width: CGFloat? = nil
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            EventCardSurface(folder: folder, width: width)
        }
        .buttonStyle(.card)
    }
}
