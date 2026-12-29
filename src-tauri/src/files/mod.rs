//! On-disk layout of downloads. Chapter numbers are padded so that whole chapters
//! list in order everywhere, even without natural sorting:
//!
//! ```text
//! <output>/One Piece/One Piece c0012.cbz
//! <output>/One Piece/One Piece c0012/001.jpg
//! <output>/One Piece/One Piece.cbz            all chapters in one file, when asked for
//! <output>/One Piece/One Piece c0012.pdf      copy of the CBZ next to it, for Kindles
//! ```

mod bundle;
mod cbz;
mod pages;
mod paths;
mod scan;

pub use bundle::update_bundle;
pub use cbz::create_cbz;
pub use pages::{Pages, open_chapter};
pub use paths::{book_dir, bundle_path, cbz_path, chapter_dir, image_name, safe_name};
pub use scan::{OnDisk, scan_book};
