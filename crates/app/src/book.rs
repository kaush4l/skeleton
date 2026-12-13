//! The book, compiled in: every Markdown file of `router/docs/learn`, in
//! its order (build.rs lists them). The Learn page shows it.

include!(concat!(env!("OUT_DIR"), "/book.rs"));

/// What the list beside the book says over a folder's first file.
pub fn heading(folder: &str) -> &'static str {
    match folder {
        "" => "The course",
        "book" => "The textbook",
        _ => "More",
    }
}
