# Brew Linux

A pure-Rust (`iced`) Linux GUI manager for **Homebrew formulae and Linux-compatible casks**, inspired by [brew-browser](https://github.com/msitarzewski/brew-browser) and built specifically to package into a universal Linux **AppImage**.

## Why Rust + `iced`?
- **No WebKitGTK / GTK / Qt dependencies:** Avoids `EGL_BAD_PARAMETER` and `g_string_free_and_steal` symbol crashes across distros.
- **Linux-Only Catalog Filtering:** Filters Homebrew's ~16,000+ packages down to only Linux-compatible formulae (`x86_64_linux`, `arm64_linux`, `all`) and Linux-compatible casks (`variations` containing Linux).
- **AppImage-safe `brew` subprocesses:** Sanitizes `LD_LIBRARY_PATH` and pins `current_dir("/")` before spawning `brew`.

## Features
- **Dashboard:** Local Homebrew environment probe, installed/outdated counts, Linux catalog stats, and quick actions (`update`, `upgrade`, `doctor`, `cleanup`).
- **Discover (Linux):** Searchable catalog of Linux formulae & casks with architecture and deprecation filters and a package detail pane.
- **Library:** Manage locally installed formulae and casks (install, uninstall, upgrade, pin/unpin).
- **Updates:** View outdated packages and upgrade individually or all at once (with `--greedy` cask option).
- **Activity:** Live streaming stdout/stderr console for running `brew` commands.
- **Settings:** Dark/Light theme, live catalog refresh from `formulae.brew.sh`, and custom `brew` binary path.

## Building Locally
```bash
cargo build --release
```

## AppImage CI
Push to `main`/`master` or tag `v*` to trigger `.github/workflows/appimage.yml`, which builds on `ubuntu-22.04` for broad `glibc` compatibility and produces `brew-linux-x86_64.AppImage`.
