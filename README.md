# IcedBrew

A fast, native Rust ([`iced`](https://iced.rs)) Linux GUI manager for **Homebrew formulae and Linux-compatible casks**, packaged as a universal Linux **AppImage** and installable via Homebrew.

## Why Rust + `iced`?

- **Zero WebKitGTK / GTK / Qt runtime issues:** Avoids `EGL_BAD_PARAMETER`, `g_string_free_and_steal`, and WebView crashes across Linux distributions.
- **True Linux-Only Catalog Filtering:** Filters Homebrew's upstream API (`formulae.brew.sh`) down to formulae with Linux bottles (`x86_64_linux`, `arm64_linux`, `all`) and casks whose Linux variations do **not** inherit `depends_on: { macos: ... }`, excluding macOS-only casks.
- **AppImage-Safe `brew` Subprocesses:** Sanitizes `LD_LIBRARY_PATH` and pins `current_dir("/")` before invoking `brew`.

## Installation

### Via Homebrew (Recommended)
```bash
brew tap PrudviTeja99/tools
brew install --cask PrudviTeja99/tools/icedbrew
```

### Via AppImage
Download the latest `icedbrew-x86_64.AppImage` from [GitHub Releases](https://github.com/PrudviTeja99/icedbrew/releases), mark it executable, and run:
```bash
chmod +x icedbrew-x86_64.AppImage
./icedbrew-x86_64.AppImage
```

## Features

- **Dashboard:** Probes the local Linuxbrew environment, shows installed/outdated counts and Linux catalog stats, and provides quick actions (`brew update`, `upgrade`, `doctor`, `cleanup` with preview, and `Brewfile` export).
- **Discover (Linux):**
  - **List & Grid Views:** Toggle between compact list rows and a responsive 2/3-column card grid.
  - **Relevance-Ranked Multi-Token Search:** Matches whitespace-separated terms across name, display name, tap, and description, ranking exact and prefix matches first.
  - **Filters:** Filter by package kind (`All`, `Formulae`, `Casks`), Linux architecture (`Auto`, `x86_64_linux`, `arm64_linux`, `All Linux`), and deprecated/disabled status.
  - **Real App Icons:** Fetches high-res cask icons from the [CaskFlow](https://github.com/alielsokary/CaskFlow) CDN with automatic fallback to homepage `apple-touch-icon.png` / favicons (also prefetched for formulae) and disk caching in `~/.cache/icedbrew/icons/`.
- **Installed Library:** Browse, filter, inspect, upgrade, reinstall, pin/unpin, or uninstall (with optional `--zap`) locally installed packages.
- **Updates:** View outdated packages and upgrade individually or all at once (with optional `--greedy` for casks).
- **Custom Taps:** Add/remove third-party Homebrew taps, browse their Linux-compatible packages alongside the official catalog, and trust untrusted cask taps in one click.
- **Activity Console:** Live streaming stdout/stderr output for all running and completed `brew` jobs.
- **Settings & Self-Update:** Dark/Light theme, custom `brew` binary path, auto-refresh catalog toggle, and built-in AppImage update checker.
- **Keyboard Shortcuts:** `Ctrl+K` (or `/`) to focus search, `Esc` to close the detail pane or clear search.

## Project Structure

```text
src/
├── main.rs          # Application entry point and window configuration
├── types.rs         # Core package, filter, view mode, and search scoring types
├── config.rs        # Persistent user settings (~/.config/icedbrew/)
├── icons.rs         # CaskFlow CDN + homepage icon fetcher, resizer, and disk cache
├── updater.rs       # GitHub Releases self-update checker for AppImage builds
├── brew/            # AppImage-safe `brew` CLI runner, streaming jobs, and tap loader
├── catalog/         # Upstream formulae.brew.sh JWS catalog loader & Linux filters
└── ui/              # Modular iced views (sidebar, dashboard, discover, library, activity, settings)
```

## Building & Testing Locally

Requires Rust (2021 edition) and Cargo:

```bash
cargo test
cargo build --release
```

## AppImage CI

Pushing to `main` or tagging `v*` triggers `.github/workflows/appimage.yml` on `ubuntu-22.04` for broad `glibc` compatibility, producing `icedbrew-x86_64.AppImage`.

## License

MIT
