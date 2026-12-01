//! A list drawn as rows (`Field::rows`): one row per line, one text input
//! per word, a remove box per row and blank rows to add, with the rows a
//! problem names marked wrong. Part of the renderer (`html.rs`).

use wick_core::Field;

use super::escape;

/// How many blank rows a list drawn as rows offers for new lines.
pub(super) const BLANK_ROWS: usize = 3;

/// A list drawn as rows: one row per line, one text input per word
/// (`<key>.<row>.<word>`), a remove box per row (`<key>.<row>.remove`), and
/// blank rows to add new lines; no JavaScript. The server joins the rows
/// back into lines (`pages::rows_to_lines`). Every input is described by
/// the field's notes and problem (`described`); the rows a problem names
/// are marked wrong.
pub(super) fn draw(f: &Field, id: &str, described: &[String], max_lines: usize, out: &mut String) {
    let key = escape(&f.key);
    let lines: Vec<&str> = f.value.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let blank = BLANK_ROWS.min(max_lines.saturating_sub(lines.len()));
    let wrong = f.problem.as_deref().map(lines_named).unwrap_or_default();
    let tied = if described.is_empty() { String::new() } else { format!(" aria-describedby=\"{}\"", described.join(" ")) };
    // The table holds the field's id, so a link to the field ("at <setting>"
    // beside a problem) lands on the rows, not on the folded-away box.
    out.push_str(&format!("<div class=\"table-wrap\"><table class=\"rows\" id=\"{id}\" aria-labelledby=\"{id}-name\"><thead><tr>"));
    for column in &f.columns {
        out.push_str(&format!("<th scope=\"col\">{}</th>", escape(column)));
    }
    out.push_str("<th scope=\"col\">remove</th></tr></thead><tbody>");
    for (row, line) in lines.iter().copied().chain(std::iter::repeat_n("", blank)).enumerate() {
        let words = split_words(line, f.columns.len());
        let invalid = if wrong.contains(&(row + 1)) { " aria-invalid=\"true\"" } else { "" };
        out.push_str("<tr>");
        for (word, column) in f.columns.iter().enumerate() {
            out.push_str(&format!(
                "<td><input type=\"text\" name=\"{key}.{row}.{word}\" value=\"{}\" aria-label=\"{}, row {}\"{tied}{invalid}></td>",
                escape(words.get(word).map(String::as_str).unwrap_or("")),
                escape(column),
                row + 1
            ));
        }
        let remove = if line.is_empty() {
            String::new()
        } else {
            format!("<input type=\"checkbox\" name=\"{key}.{row}.remove\" value=\"on\" aria-label=\"Remove row {}\">", row + 1)
        };
        out.push_str(&format!("<td>{remove}</td></tr>"));
    }
    out.push_str("</tbody></table></div>");
}

/// The line numbers a problem names: "Line 2: ..." or "line 12 is ...",
/// counted from 1, as the jobs write them.
pub(super) fn lines_named(problem: &str) -> Vec<usize> {
    // "Line 2: …", or "Lines 1, 3 and 4: …" (one problem on several lines).
    let mut named = Vec::new();
    let mut listing = false;
    for word in problem.split_whitespace() {
        let number = word.trim_end_matches([':', ',', '.', ';']).parse::<usize>().ok();
        match number {
            Some(number) if listing => {
                named.push(number);
                listing = !word.ends_with([':', '.', ';']);
            }
            _ => listing = word.eq_ignore_ascii_case("line") || word.eq_ignore_ascii_case("lines") || (listing && word == "and"),
        }
    }
    named
}

/// A line's words for `columns` inputs: one each, the last taking the rest.
fn split_words(line: &str, columns: usize) -> Vec<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    if columns == 0 || words.len() <= columns {
        return words.into_iter().map(str::to_string).collect();
    }
    let mut cut: Vec<String> = words[..columns - 1].iter().map(|w| w.to_string()).collect();
    cut.push(words[columns - 1..].join(" "));
    cut
}
