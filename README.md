# scand

A desktop app to download manga chapters, read them, and pack them for an e-reader. For Linux, Windows and macOS. The interface is in French.

## Features

- **Search** a manga by title, or paste a link to it.
- **Download** the chapters you pick, one by one or by range. A download that was stopped resumes where it was.
- **Read** in the app, one page at a time like on an e-reader: from right to left or left to right, in full screen if you like, and back at the page where you stopped.
- **Pack** chapters as CBZ, one file per chapter or one for the whole manga.
- **Fit an e-reader**: pages are cut and scaled for the screen of your Kobo or Kindle, with a PDF copy for Kindles, which do not open CBZ files.

## Install

Get the file for your system on the [releases page](https://github.com/mmaheriniaina00/scand/releases):

| System  | File                         |
| ------- | ---------------------------- |
| Linux   | `.AppImage`, `.deb`, `.rpm`, or `.pkg.tar.zst` for Arch Linux |
| Windows | `.exe`                       |
| macOS   | `.dmg`, for Apple and Intel processors |

On Arch Linux, install the package with `sudo pacman -U scand-bin-*.pkg.tar.zst`.

The app is not signed with a paid certificate, so the system warns you the first time:

- Windows: "More info", then "Run anyway".
- macOS: open the app once, then allow it in System Settings, Privacy & Security.

## Reading

| To                       | Mouse                     | Keyboard                         |
| ------------------------ | ------------------------- | -------------------------------- |
| Turn the page            | Left or right of the page | Arrows, Space, Page Up/Down      |
| Go to the first or last page |                       | Home, End                        |
| Show or hide the bar     | Middle of the page        | Enter                            |
| Full screen              | Button in the bar         | F11 or F                         |
| Close                    | Button in the bar         | Escape                           |

The bar also has the chapter, the page and the reading direction.

## Files

Chapters go in the download folder chosen in the settings, `scand` in your downloads by default:

```text
One Piece/One Piece c0012.cbz   one chapter
One Piece/One Piece.cbz         the whole manga, when packed in one file
```

Removing a manga from the library keeps its files.

## Development

Requirements: Rust, Node, pnpm and the [Tauri system dependencies](https://tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri dev      # run the app
pnpm tauri build    # build the packages of your system
```

Tests, from `src-tauri/`:

```sh
cargo test                # offline
cargo test -- --ignored   # over the network
```

The app is written in Rust with [Tauri 2](https://tauri.app). The interface, in `src/`, uses React and the [Carbon Design System](https://carbondesignsystem.com).

### Font

The interface uses [Sentient](https://www.fontshare.com/fonts/sentient). Its license allows embedding it in an app but not sharing it in a repository, so download it and put `Sentient-Variable.woff2` in `public/fonts/`, as the build on GitHub does. Without it, the interface falls back to IBM Plex Sans.

### Publish a version

1. Set the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json`, then run `cargo check` in `src-tauri/` to update `Cargo.lock`.
2. Commit, then push a tag with the same version, such as `v0.1.0`.
3. GitHub builds the installers and puts them in a draft release, to check and publish.

To build without publishing, run the "Build" workflow by hand: the installers are kept with the run.

## License

[MIT](LICENSE)
