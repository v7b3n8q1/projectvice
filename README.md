# ProjectVice

Windows x64 compatibility and translation runtime for the Xbox Series (GDK) version of the game (1.0.2.1), tuned for Radeon RX 6000 cards with 8 GB. By zariusz.

Downloads, in Releases: **ProjectVice-setup.exe** (installer) | **ProjectVice-<version>.zip** (portable). Release notes: CHANGELOG.md.

**No game files or game assets are included.** You must supply your own legally owned copy. Not affiliated with the game's publisher.

## Installation

Run `ProjectVice-setup.exe`, or extract the ZIP to a new folder on an NTFS drive (not the game's folder, not Program Files). Then open `ProjectVice-Launcher.exe`.

1. Choose the folder with the game files you legally own.
2. Open **Settings > Graphics** and select **Match my PC**. It picks settings for your card, memory and processor.
3. Press **Play**. The first start prepares shaders and takes up to about 40 minutes.

In the game: **F9** frame rate, **F10** settings.

## Requirements

- Radeon RX 6000 or newer, or GeForce RTX, with 8 GB of video memory. **Tested on a Radeon RX 6600 only.**
- A processor with AVX2, 16 GB of RAM, an SSD with about 15 GB free.
- Windows 10 or 11 and a current graphics driver.

## What is new here

- Own launcher with players (each with saves of their own), achievements and play time, F9 counter and F10 menu.
- **Match my PC**: settings picked for the computer.
- Radeon RX 6000: a smaller layout of the card's memory, memory priorities left to Windows, clarity sharpening.
- Any resolution, stretched to the full screen, with the HUD in its right proportions.
- A choice of when textures may blur as video memory fills.
- No automatic updates.

## Source

The root workspace contains the runtime: the program is in `apps/larp`, its parts are in `crates`. The desktop launcher is in `launcher`, the installer and release scripts are in `projectvice`. The sources of the shaders in `shader-replace` are in `shaders/vodka-0.8.1`.

Building needs Rust, Node.js with pnpm, Visual Studio Build Tools and the Windows SDK:

```
cargo build --release -p larp
cd launcher
pnpm install
pnpm tauri build --no-bundle
```

## Credits

Based on **vodka-rdna**.

## Licence

GPL-3.0, see LICENSE.
