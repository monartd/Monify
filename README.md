# Monify

Monify is a Rust music player for Apple Silicon Macs. It supports Spotify Connect, an optional Web Playback SDK player and local audio playback.

## Monify 0.3.6 for macOS

- Search profiles by Spotify ID, link or matching playlist owner. For wider name searches, open Spotify’s profile results inside Monify.
- Set automatic transitions to off, 1, 3 or 6 seconds. Compatible local files crossfade on the same audio device. The built-in and browser Spotify players use sequential volume changes when the SDK reports an upcoming track.
- Adjust local audio with a 6 or 12 band equalizer and seven effects. The Spotify SDK controls streaming and does not expose audio samples to the local equalizer.
- Choose 30, 60, 120, 165, 180 or 200 FPS in **Settings → Appearance → FPS limit**. The display refresh rate and rendering time determine the actual frame rate.

See the [setup and playback guide](MonifyStudio/README.md) for account access, playback options, limitations and tests.

```sh
cd MonifyStudio
./scripts/build-mac.sh
```
