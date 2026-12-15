# LRCGallery for Apple TV (`tvOS`)

Native SwiftUI Apple TV (`tvOS 18.0+`) client that streams your LRCGallery **3840px full-resolution JPEGs** directly onto your 4K TV — zero compression, zero subscriptions, and full Siri Remote control.

## Features

- **5-Tab Experience:** Home (hero banner + shelves), Events (year-filtered folders), Photos (infinite paginated timeline with Quick Filters), Collections & Siri Voice Search, and Settings.
- **Native 4K Slideshow Engine:** Shows the `2048px` WebP view instantly, upgrades to the full `3840px` JPEG, and pre-decodes upcoming photos in memory.
- **Exact Framing by Default:** Crossfade keeps full photo framing untouched; **Ken Burns (Fill Screen)** and **Cut** transitions are selectable in Settings or the Viewer HUD.
- **Safe Family Curation:** Read-only viewing + **Favorite (`♥`)** button only (hides Lightroom Rejected photos; star ratings & Reject cannot be modified accidentally from the couch).
- **Zero-Auth LAN or 6-Digit TV Pairing:** Connects directly on trusted LANs, or uses LRCGallery Web **Admin → TV Pairing** when authentication is enabled.

---

## Deploying to Your Apple TV (Wireless Xcode Install)

### 1. Pair Your Apple TV with Xcode
1. Ensure your Mac and Apple TV are on the same local network.
2. On your Apple TV, open **Settings → Remotes and Devices → Remote App and Devices**.
3. On your Mac, open **Xcode** → **Window → Devices and Simulators** (`⇧⌘2`).
4. Select your Apple TV in the left sidebar (you should see a pairing prompt), enter the 6-digit code shown on the TV screen, and wait until the Apple TV shows as paired.

### 2. Configure Local Signing (Recommended, Gitignored)
1. Open `tvos/LRCGalleryTV/LRCGalleryTV.xcodeproj` in Xcode — **OR** copy `Local.xcconfig.example` to `Local.xcconfig` and fill in your personal values:
   ```bash
   cp tvos/LRCGalleryTV/Local.xcconfig.example tvos/LRCGalleryTV/Local.xcconfig
   ```
2. In Xcode, select the **LRCGalleryTV** project → **Signing & Capabilities** → select your **Team** (even a free Personal Team Apple ID works) and set a unique **Bundle Identifier** if needed (e.g. `com.<your-name>.lrcgallerytv`).
   > Using `Local.xcconfig` keeps your Team ID and custom bundle ID out of git commits.

### 3. Build & Run
1. Select your **Apple TV** from the run destination picker at the top of Xcode.
2. Press **Run (`⌘R`)**.
3. On first launch on the TV, enter your server URL (e.g. `http://<your-nas-ip>:8090`) and select **Connect**.

### Free Apple ID Note (7-Day Re-Sign)
If you sign with a **free** Apple ID (Personal Team) rather than a paid Apple Developer membership, Apple expires sideloaded apps after **7 days**. To refresh it, just connect to Wi-Fi, open Xcode, and hit **Run (`⌘R`)** again (~15 seconds; your saved server URL & preferences remain intact).

---

## Siri Remote Controls in Full-Screen Viewer

- **Left / Right:** Previous / Next photo
- **Play / Pause:** Start or pause the 4K slideshow
- **Up:** Open bottom EXIF & curation HUD (Favorite `♥`, Slideshow Play/Pause, Transition Style)
- **Down / Menu:** Hide HUD or return to the gallery grid
