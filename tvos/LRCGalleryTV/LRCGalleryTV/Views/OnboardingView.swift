import SwiftUI

struct OnboardingView: View {
    @Environment(AppModel.self) private var model
    @State private var urlInput: String = ""

    var body: some View {
        ZStack {
            Color.studioBg.ignoresSafeArea()

            RadialGradient(
                colors: [Color.studioAmber.opacity(0.14), .clear],
                center: .top,
                startRadius: 20,
                endRadius: 680
            )
            .ignoresSafeArea()

            VStack(spacing: 38) {
                VStack(spacing: 12) {
                    HStack(spacing: 16) {
                        Image(systemName: "camera.aperture")
                            .font(.system(size: 52, weight: .semibold))
                            .foregroundStyle(Color.studioAmber)
                        Text("LRCGallery")
                            .font(.system(size: 56, weight: .bold, design: .rounded))
                            .foregroundStyle(.white)
                    }
                    Text("Native 4K Photo Gallery & Slideshow for Apple TV")
                        .font(.title3)
                        .foregroundStyle(.secondary)
                }

                Group {
                    switch model.connectionState {
                    case let .pairing(code):
                        pairingCard(code: code)
                    case .connecting:
                        VStack(spacing: 20) {
                            ProgressView()
                                .scaleEffect(1.3)
                            Text("Connecting to LRCGallery server...")
                                .font(.headline)
                                .foregroundStyle(.secondary)
                        }
                        .frame(maxWidth: 680)
                        .padding(44)
                        .background(Color.studioSurface, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
                    default:
                        serverSetupCard
                    }
                }
            }
            .padding(60)
        }
        .onAppear {
            urlInput = model.settings.serverURLString
        }
    }

    private var serverSetupCard: some View {
        VStack(alignment: .leading, spacing: 26) {
            Text("Connect to Your Server")
                .font(.title2.weight(.semibold))

            Text("Enter the address of your self-hosted LRCGallery server on your local network.")
                .font(.callout)
                .foregroundStyle(.secondary)

            TextField("http://192.168.1.10:8090", text: $urlInput)
                .keyboardType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.go)
                .onSubmit {
                    Task { await model.connect(urlString: urlInput) }
                }

            if case let .error(message) = model.connectionState {
                HStack(spacing: 12) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(Color.studioAmber)
                    Text(message)
                        .font(.callout)
                        .foregroundStyle(.white)
                }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Color.red.opacity(0.22), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            }

            HStack(spacing: 20) {
                Button {
                    Task { await model.connect(urlString: urlInput) }
                } label: {
                    Label("Connect", systemImage: "arrow.right.circle.fill")
                        .frame(minWidth: 200)
                }
                .buttonStyle(.borderedProminent)
                .tint(.studioAmber)
                .disabled(urlInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)

                Spacer()

                Text("Local network HTTP & HTTPS supported")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: 760)
        .padding(44)
        .background(Color.studioSurface, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
    }

    private func pairingCard(code: DeviceCodeResponse) -> some View {
        VStack(spacing: 26) {
            Text("Approve This Apple TV")
                .font(.title2.weight(.semibold))

            Text("Open LRCGallery on your phone or computer → **Admin → TV Pairing** and enter this 6-digit PIN:")
                .font(.callout)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)

            Text(spacedPIN(code.userCode))
                .font(.system(size: 72, weight: .bold, design: .monospaced))
                .foregroundStyle(Color.studioAmber)
                .padding(.horizontal, 40)
                .padding(.vertical, 20)
                .background(Color.studioBg, in: RoundedRectangle(cornerRadius: 20, style: .continuous))

            HStack(spacing: 12) {
                ProgressView()
                Text("Waiting for approval...")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            }

            HStack(spacing: 24) {
                Button("New PIN") {
                    Task { await model.restartPairing() }
                }
                .buttonStyle(.bordered)

                Button("Change Server") {
                    model.cancelPairing()
                }
                .buttonStyle(.bordered)
            }
        }
        .frame(maxWidth: 760)
        .padding(44)
        .background(Color.studioSurface, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
    }

    private func spacedPIN(_ raw: String) -> String {
        let chars = Array(raw)
        if chars.count == 6 {
            return "\(String(chars[0..<3])) \(String(chars[3..<6]))"
        }
        return raw
    }
}
