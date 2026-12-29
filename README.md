# Monify

Monify is a Rust music player for Apple Silicon Macs. It supports Spotify Connect, an optional Web Playback SDK player and local audio playback.

## Monify 0.3.7 for macOS

- Search by name directly in the Profiles tab using an isolated Spotify web view. Signed-out results can be limited. Use @ID or paste a link to look up a specific profile.
- Set automatic transitions to off, 1, 3 or 6 seconds. Compatible local files crossfade on the same audio device. The built-in and browser Spotify players use sequential volume changes when the SDK reports an upcoming track.
- Adjust local audio with a 6 or 12 band equalizer and seven effects. Play a file or a six-second test signal from the equalizer. The Spotify SDK controls streaming and does not expose audio samples to the local equalizer.
- Choose 30, 60, 120, 165, 180 or 200 FPS in **Settings → Appearance → FPS limit**. Lightweight glass panels reduce rendering work while scrolling. The display refresh rate and rendering time determine the actual frame rate.

See the [setup and playback guide](MonifyStudio/README.md) for account access, playback options, limitations and tests.

```sh
cd MonifyStudio
./scripts/build-mac.sh
```
