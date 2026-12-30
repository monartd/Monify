# Monify

Monify is a Rust music player for Apple Silicon Macs. It supports Spotify Connect, an optional Web Playback SDK player and local audio playback.

## Monify 0.3.9 for macOS

- Search Profiles inside Monify without a browser or Spotify window. Name matches come from known profiles and playlist owners in the accessible catalog. Use @ID or paste a profile link for a direct lookup. Spotify does not expose a global people search through the Web API.
- Set automatic transitions to off, 1, 3 or 6 seconds. Compatible local files crossfade on the same audio device. The built-in and browser Spotify players use sequential volume changes when the SDK reports an upcoming track.
- The optional **Mac output** equalizer works on a compatible default stereo output on macOS 14.2 or later. It requires explicit session confirmation and system audio permission, affects other apps, and does not record or upload audio. Compare the original with the processed signal in place. Remote devices and protected streams may be unavailable.
- Adjust local audio with a 6 or 12 band equalizer and seven effects. Continue the current track from a matching local file after playback pauses, or try a six-second test signal when idle. The Spotify SDK controls streaming and does not expose audio samples to the local equalizer.
- Choose 30, 60, 120, 165, 180 or 200 FPS in **Settings → Appearance → FPS limit**. Lightweight glass panels reduce rendering work while scrolling. The display refresh rate and rendering time determine the actual frame rate.

See the [setup and playback guide](MonifyStudio/README.md) for account access, playback options, limitations and tests.

```sh
cd MonifyStudio
./scripts/build-mac.sh
```
