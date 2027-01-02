# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

scand is a desktop app (Rust, Tauri 2, React), made on Linux and also built for Windows and macOS, that downloads manga chapters, packs them as CBZ and lets the user read them.

## Commands

From the repo root:

```sh
pnpm install
pnpm tauri dev                        # run the app
pnpm build                            # type-check and build the frontend only
pnpm tauri build --debug --no-bundle  # standalone debug binary, quick
pnpm tauri build                      # release packages of the current system
```

From `src-tauri/`:

```sh
cargo test                                        # offline tests
cargo test sites::tests::rejects_unusable_urls    # one test
cargo test -- --ignored                           # tests against the real sites
cargo clippy --all-targets
cargo fmt
```

`.github/workflows/build.yml` tests and builds on Linux, Windows and macOS: by hand (`gh workflow run build.yml`) for artifacts, or on a `v*` tag, equal to the version in `tauri.conf.json`, for a draft release. Nothing is signed with a paid certificate. The Arch Linux package is the `.deb` repacked by `packaging/arch/PKGBUILD`.

There is no frontend linter or test suite. Run the `--ignored` tests after touching `sites/`, and first when a user reports that a site stopped working.

## Architecture

The Rust side owns all state, network and disk access. React only calls commands and listens to one event.

Rust modules (`src-tauri/src/`):

- `commands/`: what the UI can call, one file per theme. Thin: they lock the state and call the modules below.
- `state.rs`: `App`, the state shared by the commands (HTTP client, store, running download, chapters open for reading).
- `store.rs`: settings and library, and the rules to add or remove a book.
- `sites/`: one file per website, plus what they share (`chapters.rs`, `html.rs`, `http.rs`).
- `covers.rs`: covers for the UI, through the `cover://` scheme.
- `cache.rs`: the files of covers and summaries in the cache folder.
- `pages.rs`: pages of the chapter being read, through the `page://` scheme.
- `download/`: the job (`mod.rs`), a chapter, an image.
- `files/`: names on disk (`paths.rs`), what is already there (`scan.rs`), CBZ and bundle writing, pages of a chapter to read (`pages.rs`).
- `reader.rs` and `pdf.rs`: page fitting and PDF output.

Frontend (`src/`): `App.tsx` only wires things together.

- `api/`: commands, types and labels of the IPC contract.
- `hooks/`: state and behaviour. `useTask` runs any async action and keeps its pending state and error.
- `utils/`: pure functions, no React.
- `components/`: display, with `@carbon/react`.
- `styles/`: Sass, see Conventions.

How it works:

- **IPC contract**: commands are in `src-tauri/src/commands/` and registered in `lib.rs`, and `src/api/` mirrors them by hand. Change both together: command names and arguments, `BookView`, `Reading`, `Settings`, `Reader`, `Hit`, `Version`, and `download::Event`.
- **Download flow**: `start_download` spawns `download::run`, which handles chapters one by one with a few images in parallel, and sends `download` events. `advance()` in `src/utils/job.ts` folds them into the per-chapter `live` state. Only one job runs at a time, guarded by `App::begin_download`. Cancelling drops the chapter's future; finished images stay on disk and are reused by the next run.
- **Chapter status comes from disk**: `files::scan_book` derives done/partial from the CBZ (per chapter or bundle) and images found, compared with the `page_counts` saved in the library. Nothing stores a "downloaded" flag. In the UI, `live` state overrides `onDisk`.
- **Bundle** (`singleCbz` setting): `files::update_bundle` runs once at the end of a job, even a cancelled one, and rewrites `<title>.cbz` from its old entries, the new chapters and any other complete chapter on disk. Chapters are recognised in it by entry name.
- **E-reader pages** (`reader` setting, `reader.rs`): always on, applied only while writing a CBZ, so image folders, resume and `page_counts` never see it. Strips are cut at page joints when most images of the chapter are a whole number of pages high (checked on the pixels), else in blank rows. An unreadable image goes in unchanged. Chapters already in a CBZ are copied as they are. For a Kindle, `pdf.rs` also writes a PDF from the finished CBZ; status still comes from the CBZ alone. A new device goes in `Reader` and in `readerNames` (`src/api/labels.ts`).
- **Finding a manga**: the search page only asks the site chosen in the settings (`Settings.site`, anime-sama by default), and does not name it. Books keep their own site, and a pasted link can be from any site. A result or a pasted link then goes through `list_versions`: on anime-sama one manga can have several scans (colour, black and white), on sushiscan both chapters and volumes, and the user picks one. `add_book` only takes the URL of a scan.
- **Our schemes on Windows**: `convertFileSrc` gives `http://cover.localhost/…` there instead of `cover://localhost/…`, so the CSP lists both forms of each scheme.
- **Covers**: `<img>` asks for `cover://localhost/<book URL>?width=<pixels>` and gets an image of that exact size, because WebKit shrinks images badly. It is cut to 5:7, except with `&whole` (`BookFlap`), as anime-sama's images are wide. `sites::Manga` finds the image from the slug, so nothing is stored in the library, and `covers.rs` keeps the originals in `~/.cache/app.scand.desktop/covers`.
- **Summaries**: no site gives them in its search results, so each card asks `load_summary` once it is in sight, which reads the page of the manga, at most 4 at a time, and keeps the text in `~/.cache/app.scand.desktop/summaries`. A card cuts the text to its size; `BookFlap`, beside the chapters, shows all of it.
- **Reading**: `ReadingView` takes the place of the whole app and shows one page at a time. `open_chapter` finds the pages in the CBZ, the bundle or the image folder, and returns their number; `<img>` then asks for `page://localhost/<book URL>?chapter=…&page=…&width=…&height=…`, scaled by `pages.rs` for the same reason as covers. Only complete chapters can be read. A chapter with glued pages (`reader::is_strip`), such as those of older CBZ files, is first cut into `~/.cache/app.scand.desktop/reading`, where the last few are kept. The place in each book is saved in the library at every page. `Reader` is the user's device, `Reading` a place in a book.
- **Book identity** is the canonical book URL produced by `sites::parse_url`. `add_book` on a known URL refreshes its chapters but keeps the title, because the title names the folders.
- **Persistence**: settings and books live in `~/.config/app.scand.desktop/library.json`. A site that is removed goes in `GONE_SITES` (`store.rs`), else a library with one of its books can no longer be read.

### Sites (`sites/`)

Adding a site means a file with `target`, `search`, `fetch_cover`, `fetch_summary`, `fetch_book` and `fetch_pages`, a `Site` variant, the branches in `sites/mod.rs`, and the matching entries in `src/api/` (`types.ts`, `labels.ts`). Parsing functions take text and do no network access so they can be unit tested. Each site has quirks:

- **anime-sama**: page counts come from a JSON endpoint keyed by the exact `#titreOeuvre` title, trailing space included, and image URLs are built from it. The domain changes often; every `anime-sama.*` host is mapped to the `BASE` constant of `anime_sama.rs`. The summary may go on about the anime: it is cut at the first paragraph that does (`ABOUT_ANIME`).
- **scan-vf.net**: images are the `data-src` attributes under `#all`.
- **sushiscan.net**: pages come from the JSON given to `ts_reader.run(…)`. Chapters and volumes of a manga are two books; the `volumes/` that ends the URL of the second is ours, the site does not know it. The code says "chapter" for both; `BookView.unit` gives the word the UI shows. URLs of chapters cannot be guessed, so they are read on the page of the manga each time. Images need a `Referer`, added by `sites::request`: use it for any request for an image. Only the first page of search results is read.

### Invariants

- Titles and chapter ids come from web pages and become paths: titles go through `files::safe_name`, chapter ids through `is_chapter_id`.
- Chapter ids are strings (`1000.5` exists), sorted numerically.
- The names built in `files/paths.rs` are how existing downloads are recognised: changing them orphans users' files. Titles are unique per folder (`unique_title`), so the same manga from two sites never mixes pages.
- Images, CBZ files and the library are written to a `.part` file, then renamed.
- An incomplete chapter never gets a CBZ, and images are numbered by position so a missing page does not shift the others.

## Conventions

- UI text and user-facing errors are in French, including Rust `Err` strings, which the UI shows as is. Code, comments, commit messages and the README are in English.
- The UI follows the Carbon Design System. Use `@carbon/react` components and Carbon's spacing and type tokens. A new component also needs its Sass import in `src/styles/_carbon.scss`.
- Carbon components are used as they come: do not restyle their shape, padding, icon position or colours. Where Carbon has a component (tag, tile, list, notification), use it rather than a custom one. Only the chapter cells and the covers are ours, square like the rest.
- There is no top bar: search, library and settings are in the sidebar.
- Startup shows no white: `lib.rs` sets the window background, then `index.html` shows `public/loading.svg` until the library is loaded (`useSplash`). Both backgrounds are copied by hand from `_palette.scss`: change them together.
- The logo is `src-tauri/icons/icon.svg`. After a change, run `pnpm tauri icon src-tauri/icons/icon.svg -o <temporary folder>` and copy back only the files listed in `tauri.conf.json`.
- Colours come from the "Chalk" palette in `src/styles/_palette.scss`, mapped to Carbon's tokens in `_theme.scss`; light or dark follows the system unless the header button overrides it (`useColorMode`, kept in `localStorage` as it only concerns the display). Elsewhere, use only `--cds-*` and `--app-*` variables.
- Icons come from `@phosphor-icons/react`. Those inside Carbon components (dialog cross, select arrow) stay Carbon's.
- The font is Sentient, in `public/fonts/`, ignored by git: its license forbids putting it in a public repository. Never commit it. IBM Plex Sans is the fallback.
- Links, focus and chapters use the `$light-action` and `$dark-action` blues of `_palette.scss`: Japanese indigo in light mode, brighter in dark mode.
- Among the chapters, blue is what the user asks for: solid when selected, pale while waiting, filling up during the download. Downloaded chapters step back, with a tick.
- `sass` stays on 1.x (Carbon's peer range). Install scripts of dependencies are off in `package.json`: Carbon's only run IBM telemetry.
