import SwiftUI

struct CollectionsSearchView: View {
    @Environment(AppModel.self) private var model
    @State private var query: String = ""
    @State private var debouncedQuery: String = ""

    private let columns = [
        GridItem(.flexible(), spacing: 24),
        GridItem(.flexible(), spacing: 24),
        GridItem(.flexible(), spacing: 24),
        GridItem(.flexible(), spacing: 24),
    ]

    var body: some View {
        NavigationStack {
            Group {
                if !debouncedQuery.isEmpty {
                    PaginatedPhotoGridView(
                        title: "Results for “\(debouncedQuery)”",
                        subtitle: nil,
                        filter: PhotoFilter(query: debouncedQuery)
                    )
                } else {
                    ScrollView(.vertical) {
                        VStack(alignment: .leading, spacing: 32) {
                            Text("Collections")
                                .font(.largeTitle.weight(.bold))
                                .foregroundStyle(.white)
                                .padding(.horizontal, 48)
                                .padding(.top, 18)

                            if model.collections.isEmpty {
                                ContentUnavailableView(
                                    "No Collections Synced",
                                    systemImage: "folder",
                                    description: Text("Use Search above to find photos by title, keyword, lens, camera, or location.")
                                )
                                .padding(.top, 60)
                            } else {
                                LazyVGrid(columns: columns, spacing: 24) {
                                    ForEach(model.collections) { item in
                                        NavigationLink(value: item) {
                                            VStack(alignment: .leading, spacing: 12) {
                                                HStack {
                                                    Image(systemName: item.isSmart ? "sparkles.rectangle.stack.fill" : "rectangle.stack.fill")
                                                        .font(.title2)
                                                        .foregroundStyle(Color.studioAmber)
                                                    Spacer()
                                                    Text("\(item.photoCount)")
                                                        .font(.callout.weight(.semibold))
                                                        .foregroundStyle(.secondary)
                                                }
                                                Text(item.name)
                                                    .font(.headline)
                                                    .foregroundStyle(.white)
                                                    .lineLimit(2)
                                                    .multilineTextAlignment(.leading)
                                                Text(item.isSmart ? "Smart Collection" : "Collection")
                                                    .font(.caption)
                                                    .foregroundStyle(.secondary)
                                            }
                                            .frame(maxWidth: .infinity, minHeight: 150, alignment: .topLeading)
                                            .padding(24)
                                            .background(Color.studioSurface)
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
                }
            }
            .navigationDestination(for: CollectionItem.self) { item in
                PaginatedPhotoGridView(
                    title: item.name,
                    subtitle: "\(item.photoCount) photos",
                    filter: PhotoFilter(collectionId: item.id)
                )
            }
        }
        .searchable(text: $query, prompt: "Search photos, places, lenses, keywords")
        .task(id: query) {
            let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
            if trimmed.isEmpty {
                debouncedQuery = ""
                return
            }
            try? await Task.sleep(for: .milliseconds(350))
            if !Task.isCancelled {
                debouncedQuery = trimmed
            }
        }
    }
}
