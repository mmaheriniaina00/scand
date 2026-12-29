# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

scand is a Linux desktop app (Rust, Tauri 2, React) that downloads manga chapters and packs them as CBZ.

## Commands

From the repo root:

```sh
pnpm install
pnpm tauri dev                        # run the app
pnpm build                            # type-check and build the frontend only
pnpm tauri build --debug --no-bundle  # standalone debug binary, quick
pnpm tauri build                      # release packages (deb, rpm, AppImage)
```

From `src-tauri/`:

```sh
cargo test                                        # offline tests
cargo test sites::tests::rejects_unusable_urls    # one test
cargo test -- --ignored                           # tests against the real sites
cargo clippy --all-targets
cargo fmt
```

There is no frontend linter or test suite. Run the `--ignored` tests after touching `sites.rs`, and first when a user reports that a site stopped working.

## Architecture

The Rust side owns all state, network and disk access. React only calls commands and listens to one event.

- **IPC contract**: commands are in `src-tauri/src/lib.rs`, and `src/api.ts` mirrors them by hand. Change both together: command names and arguments, `BookView`, `Settings`, `Reader`, and `download::Event`.
- **Download flow**: `start_download` spawns `download::run`, which handles chapters one by one with a few images in parallel, and sends `download` events. `advance()` in `src/App.tsx` folds them into the per-chapter `live` state. Only one job runs at a time, guarded by `App.running`. Cancelling drops the chapter's future; finished images stay on disk and are reused by the next run.
- **Chapter status comes from disk**: `files::scan_book` derives done/partial from the CBZ (per chapter or bundle) and images found, compared with the `page_counts` saved in the library. Nothing stores a "downloaded" flag. In the UI, `live` state overrides `onDisk`.
- **Bundle** (`singleCbz` setting): `files::update_bundle` runs once at the end of a job, even a cancelled one, and rewrites `<title>.cbz` from its old entries, the new chapters and any other complete chapter on disk. Chapters are recognised in it by entry name.
- **E-reader pages** (`reader` setting, `reader.rs`): always on, applied only while writing a CBZ, so image folders, resume and `page_counts` never see it. Strips are cut at page joints when most images of the chapter are a whole number of pages high (checked on the pixels), else in blank rows. An unreadable image goes in unchanged. Chapters already in a CBZ are copied as they are. For a Kindle, `pdf.rs` also writes a PDF from the finished CBZ; status still comes from the CBZ alone. A new device goes in `Reader` and in `readerNames` (`src/api.ts`).
- **Book identity** is the canonical book URL produced by `sites::parse_url`. `add_book` on a known URL refreshes its chapters but keeps the title, because the title names the folders.
- **Persistence**: settings and books live in `~/.config/app.scand.desktop/library.json`.

### Sites (`sites.rs`)

Adding a site means a `Site` variant, plus branches in `parse_url`, `fetch_book` and `fetch_pages`, and the matching entries in `src/api.ts`. Parsing functions take text and do no network access so they can be unit tested. Each site has quirks:

- **anime-sama**: page counts come from a JSON endpoint keyed by the exact `#titreOeuvre` title, and image URLs are built from it. The domain changes often; every `anime-sama.*` host is mapped to the `ANIME_SAMA` constant.
- **lelscan.net** (formerly lelscans.net): pages come from the `#reader-data` JSON. The site answers 200 for chapters that do not exist, so the returned chapter number must be checked.
- **scan-vf.net**: images are the `data-src` attributes under `#all`.

### Invariants

- Titles and chapter ids come from web pages and become paths: titles go through `files::safe_name`, chapter ids through `is_chapter_id`.
- Chapter ids are strings (`1000.5` exists), sorted numerically.
- The names built in `files.rs` are how existing downloads are recognised: changing them orphans users' files. Titles are unique per folder (`unique_title`), so the same manga from two sites never mixes pages.
- Images, CBZ files and the library are written to a `.part` file, then renamed.
- An incomplete chapter never gets a CBZ, and images are numbered by position so a missing page does not shift the others.

## Conventions

- UI text and user-facing errors are in French, including Rust `Err` strings, which the UI shows as is. Code, comments, commit messages and the README are in English.
- Styling is plain CSS in `src/styles.css`. Yellow (`--now`) is reserved for downloads in progress, solid ink for downloaded chapters.
