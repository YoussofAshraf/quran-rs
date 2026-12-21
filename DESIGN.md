# Design note: stack

Quran for Omarchy is a Quickshell (QML) plugin. This port is a standalone
desktop app for Linux, macOS and Windows.

## Recommendation: Rust + iced 0.14 + rodio

| Need | Choice | Why |
| --- | --- | --- |
| UI | **iced 0.14** (wgpu, tiny-skia fallback) | Pure Rust, native on all three platforms, no webview. Text goes through cosmic-text: HarfBuzz-grade shaping (rustybuzz) and the Unicode bidi algorithm, so Uthmani text with its marks renders and right-aligns correctly. Multiple windows (`iced::daemon`) give the mini-player. |
| Audio | **rodio 0.23** (symphonia MP3) | cpal underneath: ALSA/PulseAudio/PipeWire, CoreAudio, WASAPI. Its queue gives gapless ayah-to-ayah playback, replacing the plugin's two alternating players. |
| HTTP | **reqwest 0.13** + rustls | No OpenSSL to ship; HTTPS only, no redirects, 25 s timeouts, capped body reads. |
| Tray | **tray-icon 0.28** (cargo feature `tray`, on by default) | Replaces the Omarchy bar: play/pause, next, previous, show window, mini-player. |
| Notifications | **notify-rust** | Reminders on freedesktop, macOS and Windows. |
| Paths | **directories** | Platform config and data directories. |

### Rejected

- **Tauri**: needs WebKitGTK on Linux (not installed here, and a large runtime
  dependency); and the brief says never to render remote markup, which is
  easiest to guarantee with no HTML engine at all.
- **egui**: no complex-script shaping, so Arabic with harakat breaks.
- **Slint**: viable, but its Arabic/RTL support is less mature than
  cosmic-text's, and its licensing is more involved for a GPL-free app.

## Layout

- `src/model.rs`, `src/tafsir.rs`: the logic of `Model.js`, pure and unit
  tested (`tests/model.rs` ports every test of `tests/model.test.js`).
- `src/data/`: surahs and page starts, generated from the plugin's tables.
- `src/net.rs`: the only code that talks to the network, three fixed hosts.
- `src/audio.rs`: a dedicated audio thread taking commands.
- `src/storage.rs`: `config.json` (preferences) and `state.json` (progress),
  written atomically.
- `src/i18n.rs`: the plugin's English and Arabic strings, with Arabic plurals.
- `src/app/`: the iced application: reader, tafseer card, settings,
  mini-player, tray glue.

## Rules carried over

- Only `api.alquran.cloud`, `cdn.islamic.network` and `api.quran.com`, over
  HTTPS, with fixed URL shapes built from numbers and listed ids.
- Responses must name the surah/ayah and resource asked for, or are dropped.
- Remote HTML is reduced to plain text; nothing is rendered as markup.
- No shell commands, no generated content.
