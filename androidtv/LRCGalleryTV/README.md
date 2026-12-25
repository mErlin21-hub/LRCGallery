# LRCGallery for Google TV / Android TV

Native Kotlin + Jetpack Compose for TV client (`androidx.tv:tv-material`) for browsing your self-hosted LRCGallery library in 4K with full D-pad remote control.

## Features
- **Home:** Rotating landscape hero banner, Recent Events shelf, Favorites, 5 Stars, and Recently Taken shelves.
- **Events:** Browse Lightroom folders filtered by year with preserved return position.
- **Photos:** Filter chips (`All`, `Favorites`, `5 Stars`, `4+ Stars`, `Picked`), selectable sort order (`Date: Newest`, `Date: Oldest`, `Last Updated`, `Top Rated`, `Random`), infinite scroll pagination, and one-click Shuffle slideshow.
- **Collections & Search:** Debounced full-text search across titles, keywords, cameras, lenses, and locations, plus collection browsing.
- **4K Slideshow Viewer:** Full-res `full_url` playback, preloading next 2 images, keeps screen awake, D-pad left/right scrubbing, Play/Pause, live filter-wide server Shuffle loop, **Favorite (`♥`)** toggling, and **Crossfade (Exact Framing)**, **Ken Burns**, or **Cut** transitions with optional EXIF overlay.
- **Auth Support:** Automatically detects device-code pairing if authentication is enabled on your server.
- **No 7-day expiry:** Sideloaded APKs stay installed permanently on Android TV / Google TV.

## Build & Sideload

Requires **JDK 21**, **Android SDK** (`platforms;android-35`, `build-tools;35.0.0`, `platform-tools`), and **Gradle 8.10+**.

```bash
cd androidtv/LRCGalleryTV
gradle assembleRelease
```

The APK is written to `app/build/outputs/apk/release/app-release.apk` (signed with the debug key by default so anyone can build and sideload immediately; configure a custom `signingConfig` for Play Store or private distribution).

Install onto your TV over LAN (after enabling **Developer options → USB/Network debugging** on the TV):

```bash
adb connect <GOOGLE_TV_IP>:5555
adb install -r app/build/outputs/apk/release/app-release.apk
```

Optional: launch directly pre-configured to your server URL:

```bash
adb shell am start -n com.lrcgallery.tv/.MainActivity --es server_url http://192.168.1.10:8090
```

After setup, the server URL is persisted on the TV in `SharedPreferences` and can be changed anytime from **Settings → Disconnect**.
