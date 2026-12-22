<div align="center">
  <img src="packaging/icedbrew.svg" alt="IcedBrew Logo" width="96" height="96" />
  <h1>IcedBrew</h1>
  <p><strong>A fast, native Homebrew &amp; Linuxbrew GUI package manager for Linux.</strong><br />
  Browse, install, and update desktop apps (casks) and terminal tools (formulae) — built in pure Rust with <code>iced</code>.</p>

  <p>
    <a href="https://github.com/PrudviTeja99/icedbrew/releases">
      <img src="https://img.shields.io/github/v/release/PrudviTeja99/icedbrew?style=flat-square&color=f59e0b" alt="Latest Release" />
    </a>
    <a href="https://github.com/PrudviTeja99/icedbrew/actions/workflows/appimage.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/PrudviTeja99/icedbrew/appimage.yml?style=flat-square&label=build" alt="Build Status" />
    </a>
    <img src="https://img.shields.io/badge/platform-Linux%20(x86__64%20%7C%20ARM64)-38bdf8?style=flat-square" alt="Linux x86_64 and ARM64" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20iced-orange?style=flat-square" alt="Built with Rust and iced" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/license-MIT-10b981?style=flat-square" alt="MIT License" />
    </a>
  </p>

  <p>
    <a href="#features">Features</a> &middot;
    <a href="#screenshots">Screenshots</a> &middot;
    <a href="#installation">Installation</a> &middot;
    <a href="#how-it-works">How It Works</a> &middot;
    <a href="#troubleshooting">Troubleshooting</a> &middot;
    <a href="#contributing">Contributing</a>
  </p>
</div>

---

**IcedBrew** brings an App Store-style graphical desktop interface to [Homebrew on Linux](https://docs.brew.sh/Homebrew-on-Linux) (Linuxbrew). Whether you prefer a visual alternative to the `brew` CLI or want an easy way to discover Linux-compatible casks and formulae across custom taps, IcedBrew ships as a portable **AppImage** for both `x86_64` and `aarch64` (ARM64) Linux systems.

## Why IcedBrew?

- **Native & Lightweight:** Pure Rust rendering via `iced` (`wgpu` with automatic `tiny-skia` CPU fallback). No Electron, WebView, GTK, or Qt runtime required.
- **True Linux-Only Filtering:** Filters `formulae.brew.sh` down to formulae with Linux bottles (`x86_64_linux`, `arm64_linux`, `all`) and casks whose Linux variations are genuinely compatible — inspecting per-variation `depends_on`, `disabled`, and `deprecated` metadata instead of macOS defaults.
- **Instant First Launch (Offline-Ready):** Bundles compressed snapshots of the Homebrew formula and cask catalogs so you can browse and search immediately, even before refreshing or installing `brew`.
- **AppImage-Safe `brew` Execution:** Restores or clears `LD_LIBRARY_PATH` and pins `current_dir("/")` before spawning `brew`, preventing bundled AppImage libraries from interfering with host CLI tools.

---

## Screenshots

![IcedBrew Dashboard](docs/screenshots/dashboard.png)

<details>
<summary><strong>More screenshots (Discover &amp; Updates)</strong></summary>

<br />

**Discover**
![IcedBrew Discover](docs/screenshots/discover.png)

**Updates**
![IcedBrew Updates](docs/screenshots/updates.png)

</details>

---

## Features

| Area | Highlights |
| --- | --- |
| **Dashboard** | Live Linuxbrew environment probe (version, prefix, binary path), installed/outdated counts, updates preview, and one-click `brew doctor` (Health Check), `brew cleanup -n` (Cache Size preview), `brew cleanup` (Clear Cache), `Upgrade All`, and `~/Brewfile` backup. |
| **Discover** | Combined alphabetical view across official and third-party taps with a tap filter dropdown (`All Taps` or a specific tap). Defaults to **Graphical Apps** with **Terminal Tools** and **All** tabs, List & Grid views, relevance-ranked search, Linux architecture filter (`Auto`, `x86_64_linux`, `arm64_linux`, `All Linux`), and deprecated/disabled toggle. |
| **Preview Icons** | Fetches high-resolution cask icons from the [CaskFlow](https://github.com/alielsokary/CaskFlow) CDN with automatic fallback to homepage `apple-touch-icon.png` / favicons, off-thread resizing, and disk caching in `~/.cache/icedbrew/icons/`. |
| **Package Detail Drawer** | Install, Reinstall, Upgrade, Pin/Unpin, and Uninstall with confirmation (plus optional `--zap` to remove leftover files for casks), alongside clickable **Homepage**, **Brew Source (`.rb`)**, **Upstream Download**, and **Dependencies** links. |
| **Library & Updates** | Filter installed packages by kind (**Graphical Apps**, **Terminal Tools**, **All**) and scope (`All Installed`, `Requested`, `Dependencies`). Upgrade packages individually or all at once (`--greedy-auto-updates` for casks). |
| **Custom Third-Party Taps** | Add or remove taps in Settings, browse their formulae and casks directly inside Discover with tap badges, and run `brew trust` from the prompt when Homebrew flags an untrusted cask tap. |
| **Activity Console** | Live streaming `stdout`/`stderr` output with stage-based progress bars and per-job expand/copy controls. |
| **Settings & Self-Updater** | Persistent Dark/Light theme, 24-hour background catalog auto-refresh, custom `brew` binary path override, and a built-in GitHub Releases in-place updater for writable AppImages. |

### Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl + F` | Focus the search bar (switches to Discover if on another tab; also works in Library) |
| `Esc` | Close the Package Detail drawer, or clear the active search query |

---

## Prerequisites

IcedBrew manages packages using your local [Homebrew on Linux](https://docs.brew.sh/Homebrew-on-Linux) installation (typically `/home/linuxbrew/.linuxbrew/bin/brew`). You can still launch IcedBrew and browse the bundled catalog without `brew`, and install Homebrew whenever you are ready:

```bash
/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
```

---

## Installation

### Option 1: Via Homebrew (Recommended)

```bash
brew tap PrudviTeja99/tools
brew install --cask PrudviTeja99/tools/icedbrew
```

### Option 2: Download AppImage

Download the latest `icedbrew-<version>-x86_64.AppImage` or `icedbrew-<version>-aarch64.AppImage` from [GitHub Releases](https://github.com/PrudviTeja99/icedbrew/releases):

```bash
chmod +x icedbrew-*-x86_64.AppImage
./icedbrew-*-x86_64.AppImage
```

> **Note:** On distributions without `libfuse2` preinstalled (such as Ubuntu 24.04+), either install `libfuse2t64` or launch with `./icedbrew-*.AppImage --appimage-extract-and-run`.

### Option 3: Build from Source

Requires **Rust** (2021 edition), **Cargo**, and Linux display/font development libraries. On Debian/Ubuntu:

```bash
sudo apt-get install -y --no-install-recommends \
  pkg-config libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libfontconfig1-dev libgl1-mesa-dev
```

Then run tests and build the release binary:

```bash
git clone https://github.com/PrudviTeja99/icedbrew.git
cd icedbrew
cargo test
cargo build --release
```

The compiled binary is written to `target/release/icedbrew`.

### Uninstalling

- **Via Homebrew:** `brew uninstall --cask icedbrew`
- **Via AppImage:** Delete the `.AppImage` file.
- **Optional cleanup** (removes saved preferences, cached catalog, and icons):

  ```bash
  rm -rf ~/.config/icedbrew ~/.local/share/icedbrew ~/.cache/icedbrew
  ```

---

## How It Works

```mermaid
flowchart LR
    A["Bundled Snapshot (data/catalog)"] --> C["Linux Compatibility Filter"]
    B["formulae.brew.sh API (24h refresh)"] --> C
    C --> D["IcedBrew UI (Rust + iced)"]
    E["Custom Taps (brew tap)"] --> D
    D --> F["AppImage-Safe brew Runner"]
    F --> G["Host Homebrew / Linuxbrew"]
```

1. **Instant catalog loading:** On startup, IcedBrew loads the cached user catalog if available, falling back to the compressed snapshot embedded directly in the binary. When auto-refresh is enabled, snapshots older than 24 hours refresh in the background from `https://formulae.brew.sh/api/`.
2. **Accurate Linux filtering:** Formulae are checked for Linux bottle support (`x86_64_linux`, `arm64_linux`, `all`), and casks are evaluated against their Linux-specific variations rather than macOS defaults.
3. **Clean host execution:** Running `brew` from an AppImage can break host tools if bundled shared libraries leak into `LD_LIBRARY_PATH`. IcedBrew restores `APPIMAGE_ORIG_LD_LIBRARY_PATH` (saved by `packaging/AppRun`) or clears `LD_LIBRARY_PATH` and sets `current_dir("/")` before running every `brew` command.

### Configuration & Data Locations

| Purpose | Path |
| --- | --- |
| User preferences (theme, filters, custom `brew` path) | `~/.config/icedbrew/config.json` |
| Refreshed Linux catalog cache | `~/.local/share/icedbrew/catalog/` |
| Cached package preview icons | `~/.cache/icedbrew/icons/` |
| Exported package backup | `~/Brewfile` |

---

## Troubleshooting

- **AppImage fails to start with a FUSE error:** Install `libfuse2t64` (Ubuntu 24.04+) / `fuse2`, or run `./icedbrew-*.AppImage --appimage-extract-and-run`.
- **Sidebar shows "Brew Not Found":** Verify Homebrew is installed, or set your binary path explicitly (for example `/home/linuxbrew/.linuxbrew/bin/brew`) under **Settings → Custom Brew Binary Path**.
- **Third-party cask tap shows "Untrusted":** Homebrew requires trusting external taps before loading or installing their casks. Click **Trust** on the banner in **Discover** or next to the tap in **Settings** (runs `brew trust <tap>`).
- **In-place app update button is disabled:** Self-updating is only enabled when running a writable AppImage. For native builds or read-only locations (such as system directories), use **View Release** or a manager like Gear Lever.

---

## Project Structure

```text
├── data/catalog/      # Bundled compressed Homebrew catalog snapshots
├── docs/screenshots/  # README UI screenshots
├── packaging/         # AppRun wrapper, .desktop entry, and SVG icon
└── src/
    ├── brew/          # AppImage-safe brew CLI runner and JSON parsers
    ├── catalog/       # Bundled/cached catalog loading and Linux filtering
    ├── ui/            # iced views (dashboard, discover, library, activity, settings)
    ├── config.rs      # Persistent JSON configuration
    ├── icons.rs       # Async icon fetching, resizing, and disk cache
    ├── types.rs       # Shared package, filter, and job models
    └── updater.rs     # GitHub Releases semver check & AppImage updater
```

---

## Contributing

Bug reports, feature requests, and pull requests are welcome!

- **Found a bug or have an idea?** [Open an issue](https://github.com/PrudviTeja99/icedbrew/issues).
- **Submitting a PR?** Please run `cargo test` and `cargo clippy` before pushing changes.

---

## License

Licensed under the [MIT License](LICENSE).
