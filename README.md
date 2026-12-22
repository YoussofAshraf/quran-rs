# Quran — القرآن الكريم

A desktop app for reading and listening to the Holy Quran on Linux, macOS and
Windows. It is a Rust port of the [Quran for Omarchy](https://github.com/YoussofAshraf/omarchy-quran)
shell plugin: the same reader, reciters, tafseer card, daily page target and
reminders, in a native window with a tray icon and a mini player in place of
the Omarchy bar.

![Quran: the reader with the tafseer card, the Arabic interface and the mini player](docs/showcase.png)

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

Download a package from the latest
[release](https://github.com/YoussofAshraf/quran-rs/releases), or from the
artifacts of a [workflow run](https://github.com/YoussofAshraf/quran-rs/actions).

| Platform | File | Install |
|---|---|---|
| Arch Linux | `quran-<ver>-1-x86_64.pkg.tar.zst` | `sudo pacman -U quran-*.pkg.tar.zst` |
| Debian 12+, Ubuntu 22.04+ | `quran_<ver>-1_amd64.deb` | `sudo apt install ./quran_*.deb` |
| Fedora | `quran-<ver>-1.x86_64.rpm` | `sudo dnf install ./quran-*.rpm` |
| Windows 10/11 x64 | `quran-<ver>-windows-x86_64-setup.exe` | Run it. Installs for the current user by default, with a Start menu entry and an uninstaller. |
| macOS 11+ (Apple silicon and Intel) | `quran-<ver>-macos-universal.dmg` | Drag Quran to Applications. It is ad-hoc signed, not notarized: right-click it and choose Open the first time, or run `xattr -dr com.apple.quarantine /Applications/Quran.app`. |

Portable archives (no installer) are also built: `quran-linux-x86_64.tar.gz`,
`quran-windows-x86_64.zip`, `quran-macos-aarch64.zip` and
`quran-macos-x86_64.zip`.

On Linux the tray icon needs `libayatana-appindicator` (the packages recommend
it); without it the app runs with no tray.

To build and install the Arch package from a checkout:

```sh
cd packaging/arch && makepkg -si
```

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

## CI and packaging

| Workflow | Runs on | Output |
|---|---|---|
| [`ci.yml`](.github/workflows/ci.yml) | push to main, pull requests | fmt, clippy (with and without the tray), tests and a build on Linux, macOS and Windows |
| [`package-arch.yml`](.github/workflows/package-arch.yml) | by hand, releases | pacman package from [`packaging/arch/PKGBUILD`](packaging/arch/PKGBUILD), test-installed in an Arch container |
| [`package-debian.yml`](.github/workflows/package-debian.yml) | by hand, releases | `.deb` (cargo-deb, built on Ubuntu 22.04), test-installed in Debian 12 |
| [`package-fedora.yml`](.github/workflows/package-fedora.yml) | by hand, releases | `.rpm` (cargo-generate-rpm), built and test-installed in Fedora |
| [`package-windows.yml`](.github/workflows/package-windows.yml) | by hand, releases | Inno Setup installer from [`packaging/windows/quran.iss`](packaging/windows/quran.iss), silently installed and uninstalled as a check |
| [`package-macos.yml`](.github/workflows/package-macos.yml) | by hand, releases | universal `.dmg` with `Quran.app` |
| [`build.yml`](.github/workflows/build.yml) | by hand, releases | portable archives |
| [`release.yml`](.github/workflows/release.yml) | a `v*` tag | runs all of the above and attaches the files to one GitHub release |

To release: set `version` in `Cargo.toml` (and the `<release>` in
`packaging/linux/*.metainfo.xml`), commit, then `git tag v<version> && git push --tags`.
The icons in `packaging/icons/` are drawn by `make_icons.py`, the same
drawing as the in-app icon.

## Layout

See [DESIGN.md](DESIGN.md) for the stack and module layout.

## License

MIT, see [LICENSE](LICENSE). The bundled fonts are under the SIL Open Font
License: Amiri Quran ([OFL-Amiri.txt](assets/fonts/OFL-Amiri.txt)) and Noto
Naskh Arabic ([OFL-NotoNaskhArabic.txt](assets/fonts/OFL-NotoNaskhArabic.txt)).
Quran text, audio and tafseer come from the services above under their own
terms.
