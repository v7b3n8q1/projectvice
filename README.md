<p align="center">
  <img src="projectvice/baner.png" alt="ProjectVice: tuned for Radeon RX 6000 with 8 GB" width="100%">
</p>

<p align="center">
  <b>Runs the Xbox Series (GDK) version of the game, 1.0.2.1, on Windows. Made with an RX 6600 in mind.</b>
</p>

<p align="center">
  <a href="https://github.com/v7b3n8q1/projectvice/releases/latest"><b>Download</b></a> &nbsp;·&nbsp;
  <a href="CHANGELOG.md">What is new</a> &nbsp;·&nbsp;
  <a href="#getting-started">Getting started</a> &nbsp;·&nbsp;
  <a href="#something-is-wrong">Something is wrong</a>
</p>

> [!IMPORTANT]
> **No game files are included.** You need your own legally owned copy. ProjectVice is not affiliated with the game's publisher.

## New in 0.3.1

- **8 GB cards: sharper textures in long sessions.** Free video memory is used down to 512 MB. Before, textures could stay blurry with over 1 GB unused.
- **Fewer crashes and stops.** Four more faults of the game's own code are corrected.
- **Busy crowds:** ray tracing gets more memory, so its structures are not thrown out and built again in every frame.
- **New option:** hold the frame rate in heavy places by drawing less of what is far away. Off by default.

> [!IMPORTANT]
> **The first start prepares all shaders again.** It can take up to about 40 minutes, longer on a slower PC. After that, starts are fast again.

> [!WARNING]
> **This version may have bugs.** It has been played for about 45 minutes in all, on one RX 6600. If something is wrong, click the version number in the launcher and choose **Undo the last update**, then tell me what happened.

Still open: when 8 GB of video memory is full to the brim, the rate can fall for a while, until the memory is brought back.

On 0.2.0 or 0.3.0? The launcher offers this version by itself.

## What it has

| | |
|---|---|
| **For RX 6000 with 8 GB** | Memory options that turn on by themselves, less memory for ray tracing and shadows, clarity sharpening |
| **Match my PC** | Picks the settings for your card, memory, processor and screen in one click |
| **Launcher** | Players with their own saves, achievements, play time, themes, 14 languages |
| **In the game** | F9 frame rate counter, F10 settings |
| **Picture** | FSR and XeSS upscaling, frame generation, any resolution stretched to the full screen |

## Getting started

1. Download **ProjectVice-setup.exe** and run it. Or take the ZIP and unpack it to a new folder, not the game's folder and not Program Files.
2. Open **ProjectVice-Launcher.exe** and choose the folder with your game files.
3. Go to **Settings > Graphics** and click **Match my PC**.
4. Press **Play**. The first start prepares shaders and can take up to about 40 minutes. Later starts are much faster.

**Updating by hand:** install over the old version, or unpack the ZIP over the old folder. Settings and saves stay.

## What you need

| | |
|---|---|
| **Graphics card** | Radeon RX 6000 or newer, or GeForce RTX, with 8 GB |
| **Processor** | One with AVX2 |
| **Memory** | 16 GB |
| **Disk** | An SSD with about 15 GB free, NTFS |
| **System** | Windows 10 or 11 with a current graphics driver |

Developed and tested on a Radeon RX 6600 with a Ryzen 5 5600. Other cards may work, but are not tested by me.

## Something is wrong

- **The rate falls and stays down:** video memory is probably full. Wait half a minute, then restart Windows if it has been running for days, and close other programs that use the card. If that is not enough, lower the texture detail or the draw distance, or use a lower frame generation multiplier.
- **Objects are missing in reflections or shadows:** add `LARP_RT_REBUILD_SAME` = `1` to the custom variables in the launcher.
- **Shadows of lamps flicker:** add `LARP_TWIN_PAGES` = `0`.
- **Things or their shadows appear late in busy places:** if you turned on **Hold the frame rate in heavy places** (Settings, Graphics), turn it off. It is off by default.
- **Fog or clouds look blocky or flicker:** add `LARP_LIGHT_FOG` = `0`.
- **The game crashes where 0.2.0 did not:** add `LARP_TITLE_FIXES` = `0` and tell me.
- **The rate falls after a long time and stays down, or the game stutters a lot:** add `LARP_REAL_ROOM` = `0`.
- **A new version is worse for you:** click the version number in the launcher, then **Undo the last update**.

When you report a problem, say which card and version you have, and attach `logs\launcher.log`.

## Building from source

The program is in `apps/larp` and its parts in `crates`, the launcher in `launcher`, the installer and release scripts in `projectvice`. The sources of the replacement shaders are in `shaders/vodka-0.8.1`.

You need Rust, Node.js with pnpm, Visual Studio Build Tools and the Windows SDK.

```
cargo build --release -p larp
cd launcher
pnpm install
pnpm tauri build --no-bundle
```

## Credits and licence

By zariusz. Based on **vodka-rdna**. What comes from other projects is named in the source files and in the [change log](CHANGELOG.md).

GPL-3.0, see [LICENSE](LICENSE).
