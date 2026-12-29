# scand

An app for Linux, Windows and macOS to download manga chapters and pack them as CBZ.
Written in Rust, Tauri 2 and React. The interface is in French.

Search a manga by title on every site at once, or paste a link to it. Downloaded chapters can be read in the app, one page at a time, from right to left or left to right.

Supported sites: anime-sama, scan-vf.net, lelscan.net (formerly lelscans.net).

## Install

The installers are on the [releases page](https://github.com/mmaheriniaina00/scand/releases). They are not signed with a paid certificate, so the first launch needs a confirmation:

- Windows: "More info", then "Run anyway".
- macOS: open the app once, then allow it in System Settings, Privacy & Security.

To publish a version, set it in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json`, then push a tag such as `v0.1.0`: the installers are built and put in a draft release.

## Development

Requirements: Rust, Node, pnpm and the [Tauri system dependencies](https://tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri dev      # run the app
pnpm tauri build    # build the packages
```

Tests, from `src-tauri/`:

```sh
cargo test                # offline
cargo test -- --ignored   # against the real sites, to spot changes on their side
```

## Font

The interface uses [Sentient](https://www.fontshare.com/fonts/sentient). Its license allows embedding it in an app but not sharing it in a repository, so download it and put `Sentient-Variable.woff2` in `public/fonts/`, as the build on GitHub does. Without it, the interface falls back to IBM Plex Sans.

## Layout

- `src-tauri/src/commands/`: what the interface can call
- `src-tauri/src/sites/`: searches each site, reads its URLs and pages
- `src-tauri/src/covers.rs`: covers shown in the interface, kept in `~/.cache/app.scand.desktop/covers`
- `src-tauri/src/pages.rs`: pages shown while reading. Glued pages are cut first, and kept in `~/.cache/app.scand.desktop/reading`
- `src-tauri/src/download/`: download, resume, cancel
- `src-tauri/src/files/`: file names and CBZ (`One Piece/One Piece c0012.cbz`, or `One Piece/One Piece.cbz` when all chapters are packed together)
- `src-tauri/src/reader.rs`: cuts, scales and centres pages for the chosen Kobo or Kindle
- `src-tauri/src/pdf.rs`: PDF copy of each CBZ for Kindles, which do not open CBZ files
- `src-tauri/src/store.rs`: settings and library (`~/.config/app.scand.desktop/library.json`)
- `src/`: React interface, built with the [Carbon Design System](https://carbondesignsystem.com)

## License

[MIT](LICENSE)
