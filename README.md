# Monify

Monify is a Rust music player for Windows x64 and Apple Silicon Macs. It supports local playback and Spotify Connect.

## Monify 0.5.0 for Windows

[Download the Windows installer](https://github.com/monartd/Monify/releases/download/v0.5.0/Monify-Setup-x64.exe) · [Release notes and SHA-256](https://github.com/monartd/Monify/releases/tag/v0.5.0) · [Installation guide](MonifyStudio/docs/WINDOWS.md)

- Install for the current user with a Start menu shortcut and an optional desktop shortcut.
- Check for stable GitHub releases on startup. Choose **Güncelle** to download, verify and restart. The player keeps settings and starts normally offline.
- Use local files with WASAPI, EQ and effects. Spotify playback requires Premium and an open Monify browser tab on Windows.

The installer is unsigned. Installation and upgrade tests ran under Wine on Apple Silicon. Native Windows hardware and live Spotify playback remain unverified. See the [test and distribution review](MonifyStudio/docs/DISTRIBUTION.md).

Monify's original code is [proprietary](LICENSE). [Third-party terms](MonifyStudio/THIRD_PARTY_LICENSES) apply separately.

## Monify 0.4.0 for macOS

- Open Cinema from the player bar. It shares the current playback position and queue. Press Esc to return.
- Choose from 20 palettes and select a separate background. Options include the theme, a dark blurred cover, the existing animation and a solid color picker. Missing artwork falls back to the theme.
- Preview up to 16 Turkish-compatible font families. Choose a weight and adjust frame and button corners independently. Reset appearance without losing your library.
- Browse podcasts and audiobooks even with an empty saved library. Saved items and discovery results load separately. Availability depends on the [Spotify catalog and account market](https://developer.spotify.com/documentation/web-api/reference/search).
- Switch between Off, Normal and Smart shuffle. Smart shuffle spaces out artists and albums, weighs recent plays and favorites, and marks related tracks from the loaded library and catalog with a sparkle.

[Cinema](MonifyStudio/docs/previews/sinema.png) · [Compact window](MonifyStudio/docs/previews/sinema-dar.png) · [Themes](MonifyStudio/docs/previews/temalar.png) · [Color picker](MonifyStudio/docs/previews/renk.png) · [Settings](MonifyStudio/docs/previews/ayarlar.png)

## Playback and library

- Search Profiles inside Monify without a browser or Spotify window. Name matches come from known profiles and playlist owners in the accessible catalog. Use @ID or paste a profile link for a direct lookup. Spotify does not expose a global people search through the Web API.
- Set automatic transitions to off, 1, 3 or 6 seconds. Compatible local files crossfade on the same audio device. The built-in and browser Spotify players use sequential volume changes when the SDK reports an upcoming track.
- Save a Spotify playlist from its collection page. Older sessions may need **Renew access** followed by **Save**. The app uses Spotify's documented playlist write and artist follow permissions.
- Switch EQ on or off with one button. The spectrum reads 40 live bands while audio is available, including when the response curve is visible. The optional system EQ requires permission from macOS and a compatible stereo output on macOS 14.2 or later. It affects other apps on the output. Remote devices and protected streams may be unavailable.
- The moving background takes its colors from album art. Playback, style hints, and available audio levels influence motion. Pausing or reducing motion stops the animation.
- Adjust local audio with a 6 or 12 band equalizer, 24 presets and 15 effects. Continue the current track from a matching local file after playback pauses, or try a six-second test signal when idle. The Spotify SDK controls streaming and does not expose audio samples to the local equalizer.
- Choose 30, 60, 120, 165, 180 or 200 FPS in **Settings → Appearance → FPS limit**. Lightweight glass panels reduce rendering work while scrolling. The display refresh rate and rendering time determine the actual frame rate.

See the [setup and playback guide](MonifyStudio/README.md) for account access, playback options, limitations and tests.

```sh
cd MonifyStudio
./scripts/build-mac.sh
```
