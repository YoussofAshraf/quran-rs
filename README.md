# Quran — القرآن الكريم

A desktop app for reading and listening to the Holy Quran on Linux, macOS and
Windows. It is a Rust port of the [Quran for Omarchy](https://github.com/YoussofAshraf/omarchy-quran)
shell plugin: the same reader, reciters, tafseer card, daily page target and
reminders, in a native window with a tray icon and a mini player in place of
the Omarchy bar.

## Features

- **Uthmani text** of every surah, from `api.alquran.cloud`, drawn right to
  left with the bundled Amiri Quran or Noto Naskh Arabic font.
- **20 reciters** streamed from `cdn.islamic.network`. Ayat play gaplessly.
  Changing the reciter mid-surah carries on from the same ayah. Click any ayah
  to recite from there.
- **Ayah tracker**: the ayah being recited is framed and kept in view, the
  others fade back, and a bar under it fills as the reciter goes.
- **Repeat** (off, surah, ayah), **auto-next** surah, and a **sleep timer**
  (15, 30, 45, 60 or 90 minutes, or the end of the surah).
- **Tafseer card** on hover or with `t`, from `api.quran.com`: word by word,
  al-Muyassar, Ibn Kathir in Arabic and English, and a translation. Badges show
  the juz, hizb, page, sajda and Meccan or Medinan. In a wide window the card
  docks beside the text.
- **Daily target** in Mushaf pages, with progress and a streak. `m` marks the
  current page read.
- **Reminders**: desktop notifications at chosen times and days, skipped once
  the target is met, plus an optional Friday reminder for Al-Kahf.
- **English and Arabic** interface. Arabic mirrors the whole layout.
- **Tray icon** with show, mini player, play/pause, previous, next, stop and
  quit. **Mini player**: a small fixed-size window (`w`).
- **Theme**: system light or dark, or a fixed light or dark. On Omarchy,
  "System" follows the current Omarchy theme's colours.

## Controls

| Input | Action |
|---|---|
| `Space` | Play / pause |
| `↓` / `↑` (or `j` / `k`) | Next / previous ayah |
| `n` / `p` | Next / previous surah |
| `s` | Sleep timer: off → 15 → 30 → 45 → 60 → 90 min → end of surah |
| `r` | Repeat: off → surah → ayah |
| `a` | Auto-play the next surah on or off |
| `t` | Tafseer of the current ayah (again to close) |
| `m` | Mark the current page read and go to the next |
| `w` | Mini player on or off |
| `+` / `-` | Larger / smaller text |
| `,` | Settings |
| `Esc` | Close the tafseer, then the settings |
| Hover an ayah | Show its tafseer (can be turned off in settings) |
| Click an ayah | Recite from there |

Tray menu: left click shows the window. Closing the window hides it to the
tray when "close to tray" is on (the default when a tray is available).

There is no global hotkey. Bind one in your desktop to launch `quran`; a
second launch is not yet routed to the running instance. On Wayland
and X11 the window's app id (class) is `io.github.youssofashraf.quran`, so
window rules can match it. The mini player has a fixed size, so tiling window
managers float it.

## Where your data lives

| | Linux | macOS | Windows |
|---|---|---|---|
| Preferences (`config.json`) | `~/.config/quran/` | `~/Library/Application Support/io.github.youssofashraf.quran/` | `%APPDATA%\youssofashraf\quran\config\` |
| Progress (`state.json`) | `~/.local/share/quran/` | `~/Library/Application Support/io.github.youssofashraf.quran/` | `%APPDATA%\youssofashraf\quran\data\` |

Both files are written atomically. On first run on Linux, if there is no
`state.json` yet, the app imports reading progress from the Omarchy plugin's
`~/.local/state/omarchy/quran.json`. It only reads that file and never writes
to it.

## Network and privacy

The app talks to three fixed HTTPS hosts and nothing else:

- `api.alquran.cloud`: surah text and the audio links for the chosen reciter.
- `cdn.islamic.network`: the recitation audio. Only links on this CDN are
  accepted.
- `api.quran.com`: tafseer, translation and word-by-word data.

Request URLs are built only from numbers (surah, ayah) and ids from built-in
lists. There are no redirects. Requests time out after 25 s. Bodies are capped
at 4 MB for JSON and 16 MB for audio. Each answer must name the surah, ayah and
resource that were asked for, or it is dropped. Remote HTML is reduced to plain
text; no remote markup is ever rendered. The app runs no shell commands and
shows no generated content. Nothing is sent about you.

## Install

Download the archive for your platform from the
[Build workflow](../../actions/workflows/build.yml) artifacts or a release:

- **Linux x86_64**: `quran-linux-x86_64.tar.gz`. Needs ALSA (or PipeWire's ALSA
  plugin) and GTK 3. For the tray icon you also need `libayatana-appindicator3`
  (or `libappindicator3`); without it the app runs with no tray.
- **Windows x64**: `quran-windows-x86_64.zip`, then run `quran.exe`.
- **macOS**: `quran-macos-aarch64.zip` (Apple silicon) or
  `quran-macos-x86_64.zip` (Intel). The app is ad-hoc signed, not notarized:
  right-click `Quran.app` and choose Open the first time, or run
  `xattr -dr com.apple.quarantine Quran.app`.

## Build from source

Rust stable (edition 2024). On Debian or Ubuntu:

```sh
sudo apt install pkg-config libasound2-dev libgtk-3-dev \
  libayatana-appindicator3-dev libxkbcommon-dev libwayland-dev
```

On Arch: `alsa-lib gtk3 libayatana-appindicator`. macOS and Windows need
nothing beyond the Rust toolchain (and CMake on Windows).

```sh
cargo run --release
cargo build --release --no-default-features   # without the tray icon (and GTK)
cargo test
```

Set `RUST_LOG=info` (or `debug`) to see logs.

### Patched dependency

`patches/iced_graphics` is iced_graphics 0.14.0 with a one-line fix. Upstream,
single-line right-to-left paragraphs are drawn shifted right by the unused
width, which cuts off the start of short ayat. See
[patches/README.md](patches/README.md). Remove the patch once iced ships the
fix.

## CI

- [`ci.yml`](.github/workflows/ci.yml): on pushes and pull requests, runs fmt,
  clippy (with and without the tray), the tests and a build on Linux, macOS and
  Windows.
- [`build.yml`](.github/workflows/build.yml): run by hand or by pushing a `v*`
  tag. Builds release archives for Linux x86_64, Windows x64, macOS Apple
  silicon and macOS Intel. A tag also attaches them to a GitHub release.

## Layout

See [DESIGN.md](DESIGN.md) for the stack and module layout.

## License

MIT, see [LICENSE](LICENSE). The bundled fonts are under the SIL Open Font
License: Amiri Quran ([OFL-Amiri.txt](assets/fonts/OFL-Amiri.txt)) and Noto
Naskh Arabic ([OFL-NotoNaskhArabic.txt](assets/fonts/OFL-NotoNaskhArabic.txt)).
Quran text, audio and tafseer come from the services above under their own
terms.
