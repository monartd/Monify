# Monify

Monify is a Rust music player for Apple Silicon Macs. It supports Spotify Connect, an optional Web Playback SDK player and local audio playback.

## Monify 0.3.11 for macOS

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
