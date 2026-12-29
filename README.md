# Monify
A beautifully crafted Spotify Connect client for macOS and iOS, featuring a Liquid Glass interface, SwiftUI, Rust-powered queue management, customizable visuals, and FX Studio. Designed by Monart Dev.

## Monify Studio 0.3.3 for macOS

Choose a frame rate limit of 30, 60, 120, 165, 180 or 200 FPS in **Settings → Appearance → FPS limit**. The display refresh rate and rendering time determine the actual frame rate. Use **Reduce motion** to disable animated transitions.

The [Rust application](MonifyStudio/) targets Apple Silicon Macs. See the [setup and playback guide](MonifyStudio/README.md) for Spotify Connect, the optional Web Playback SDK player, and local audio effects.

```sh
cd MonifyStudio
./scripts/build-mac.sh
```
