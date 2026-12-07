<div align="center">
  <img src="packaging/icedbrew.svg" alt="IcedBrew Logo" width="96" height="96" />
  <h1>IcedBrew</h1>
  <p><strong>A fast, native Rust &amp; <code>iced</code> GUI manager for Homebrew formulae and Linux casks.</strong></p>

  <p>
    <a href="https://github.com/PrudviTeja99/icedbrew/releases">
      <img src="https://img.shields.io/github/v/release/PrudviTeja99/icedbrew?style=flat-square&color=f59e0b" alt="Latest Release" />
    </a>
    <a href="https://github.com/PrudviTeja99/icedbrew/actions/workflows/appimage.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/PrudviTeja99/icedbrew/appimage.yml?style=flat-square" alt="Build Status" />
    </a>
    <img src="https://img.shields.io/badge/platform-Linux%20(x86__64%20%7C%20ARM64)-38bdf8?style=flat-square" alt="Linux x86_64 and ARM64" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20iced-orange?style=flat-square" alt="Built with Rust and iced" />
    <a href="#license">
      <img src="https://img.shields.io/badge/license-MIT-10b981?style=flat-square" alt="MIT License" />
    </a>
  </p>
</div>

---

**IcedBrew** brings an App Store-style graphical experience to [Homebrew on Linux](https://docs.brew.sh/Homebrew-on-Linux), built from the ground up in pure Rust with [`iced`](https://iced.rs) and packaged as a portable **AppImage** for `x86_64` and `aarch64` Linux machines.

## Why IcedBrew?

- **No WebKitGTK / GTK / Qt Dependencies:** Pure Rust rendering (`wgpu` with automatic `tiny-skia` CPU fallback) eliminates `EGL_BAD_PARAMETER`, Wayland/NVIDIA WebView crashes, and `libglib` symbol mismatches across Linux distributions.
- **True Linux-Only Filtering:** Filters `formulae.brew.sh` down to formulae with Linux bottles (`x86_64_linux`, `arm64_linux`, `all`) and casks whose Linux variations are genuinely Linux-compatible (checking per-variation `depends_on`, `disabled`, and `deprecated` flags rather than macOS defaults).
- **AppImage-Safe `brew` Execution:** Restores/clears `LD_LIBRARY_PATH` and pins `current_dir("/")` before spawning `brew`, preventing bundled AppImage libraries from interfering with host CLI tools.

---

## Installation

### Option 1: Via Homebrew (Recommended)

```bash
brew tap PrudviTeja99/tools
brew install --cask PrudviTeja99/tools/icedbrew
```

### Option 2: Download AppImage

Grab the latest `icedbrew-<version>-x86_64.AppImage` or `icedbrew-<version>-aarch64.AppImage` from [GitHub Releases](https://github.com/PrudviTeja99/icedbrew/releases):

```bash
chmod +x icedbrew-*-x86_64.AppImage
./icedbrew-*-x86_64.AppImage
```

> **Note:** On distributions without `libfuse2` installed (such as Ubuntu 24.04+), either install `libfuse2t64` or run `./icedbrew-*.AppImage --appimage-extract-and-run`.

---

## Features

| Area | Highlights |
| --- | --- |
| **Dashboard** | Live Linuxbrew environment probe, installed/outdated stats, Linux Casks spotlight, and one-click `brew update`, `upgrade`, `doctor`, `cleanup`, and `~/Brewfile` export. |
| **Discover (Linux)** | List & Grid views, relevance-ranked multi-token search, filters by kind (`All`, `Formulae`, `Casks`), Linux architecture (`Auto`, `x86_64_linux`, `arm64_linux`, `All Linux`), and deprecated/disabled toggle. |
| **Preview Icons** | Fetches high-res cask icons from the [CaskFlow](https://github.com/alielsokary/CaskFlow) CDN with automatic fallback to homepage `apple-touch-icon.png` / favicons, off-thread resizing, and disk caching in `~/.cache/icedbrew/icons/`. |
| **Package Detail Drawer** | Install, Reinstall, Upgrade, Pin/Unpin, Uninstall with confirmation (plus `--zap` option for casks), clickable **Homepage**, **Brew Source (.rb)**, **Upstream Download**, and **Dependencies**. |
| **Installed Library & Updates** | Filter installed packages (`All Installed`, `Requested`, `Dependencies`), check for updates, and upgrade individually or all at once (`--greedy` option for casks). |
| **Custom Third-Party Taps** | Add/remove taps in Settings, browse their formulae/casks directly in Discover with tap badges, and trust untrusted cask taps (`brew trust`) when prompted. |
| **Activity Console** | Live streaming stdout/stderr output with stage-based progress bars and per-job expand/copy controls. |
| **Settings & Self-Updater** | Persistent Dark/Light theme (`~/.config/icedbrew/config.json`), 24-hour background catalog auto-refresh, cleanup space preview (`brew cleanup -n`), custom `brew` path, and built-in GitHub Releases AppImage updater. |

### Keyboard Shortcuts

- `Ctrl + F` — Switch to Discover (if needed) and focus the search bar
- `Esc` — Close the Package Detail pane (or clear the active search query)

---

## Project Structure

```text
src/
├── main.rs          # Application entry point and window configuration
├── types.rs         # Core package, filter, job progress, and search scoring types
├── config.rs        # Persistent user settings (~/.config/icedbrew/config.json)
├── icons.rs         # CaskFlow CDN + homepage icon fetcher, resizer, and disk cache
├── updater.rs       # GitHub Releases self-update checker & in-place AppImage replacer
├── brew/            # AppImage-safe `brew` CLI runner, streaming jobs, and custom tap loader
├── catalog/         # Upstream formulae.brew.sh catalog loader, cache, & Linux filters
└── ui/              # Modular iced views (sidebar, dashboard, discover, library, activity, settings, components, theme)
```

---

## Building from Source

### Prerequisites

- **Rust** (2021 edition) and **Cargo**
- Linux display & font development libraries (`pkg-config`, `fontconfig`, `libxkbcommon`, `wayland`, `libx11`, `libxcursor`, `libxrandr`, `libxi`, `mesa`)

```bash
cargo test
cargo build --release
```

## CI / AppImage Releases

[`.github/workflows/appimage.yml`](.github/workflows/appimage.yml) builds release binaries on `ubuntu-22.04` (`x86_64`) and `ubuntu-22.04-arm` (`aarch64`) for broad `glibc` compatibility, packages both AppImages with `appimagetool`, and publishes them to [GitHub Releases](https://github.com/PrudviTeja99/icedbrew/releases).

---

## License

MIT
