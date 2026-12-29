# scand

A Linux app to download manga chapters and pack them as CBZ.
Written in Rust, Tauri 2 and React. The interface is in French.

Supported sites: anime-sama, scan-vf.net, lelscan.net (formerly lelscans.net).

## Development

Requirements: Rust, Node, pnpm and the [Tauri system dependencies](https://tauri.app/start/prerequisites/#linux).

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

## Layout

- `src-tauri/src/sites.rs`: reads the URLs and pages of each site
- `src-tauri/src/download.rs`: download, resume, cancel
- `src-tauri/src/files.rs`: file names and CBZ (`One Piece/One Piece c0012.cbz`, or `One Piece/One Piece.cbz` when all chapters are packed together)
- `src-tauri/src/reader.rs`: cuts, scales and centres pages for the chosen Kobo or Kindle
- `src-tauri/src/pdf.rs`: PDF copy of each CBZ for Kindles, which do not open CBZ files
- `src-tauri/src/store.rs`: settings and library (`~/.config/app.scand.desktop/library.json`)
- `src/`: React interface

## License

[MIT](LICENSE)
