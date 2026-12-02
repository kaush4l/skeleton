//! A list drawn as rows (`Field::rows`): one row per line, one text input
//! per word, a remove box per row and blank rows to add, with the rows a
//! problem names marked wrong. Part of the renderer (`html.rs`).

use wick_core::field::UNFILLED;
use wick_core::Field;

use super::escape;

/// How many blank rows a list drawn as rows offers for new lines.
pub(super) const BLANK_ROWS: usize = 3;

/// A list drawn as rows: one row per line, one input per word
/// (`<key>.<row>.<word>`; a choice where the column takes a fixed set of
/// words), a remove box per row (`<key>.<row>.remove`), and blank rows to
/// add new lines; no JavaScript. The server joins the rows back into lines
/// (`pages::rows_to_lines`). Every input is described by the field's notes
/// and problem (`described`); the cells a problem names are marked wrong:
/// its column in its rows, or the whole row when it names no column.
pub(super) fn draw(f: &Field, id: &str, described: &[String], max_lines: usize, out: &mut String) {
    let key = escape(&f.key);
    let lines: Vec<&str> = f.value.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let blank = BLANK_ROWS.min(max_lines.saturating_sub(lines.len()));
    let columns: Vec<&str> = f.columns.iter().map(String::as_str).collect();
    let wrong = f.problem.as_deref().map(|p| cells_named(p, &columns)).unwrap_or_default();
    let tied = if described.is_empty() { String::new() } else { format!(" aria-describedby=\"{}\"", described.join(" ")) };
    // The table holds the field's id, so a link to the field ("at <setting>"
    // beside a problem) lands on the rows, not on the folded-away box.
    out.push_str(&format!("<div class=\"table-wrap\"><table class=\"rows\" id=\"{id}\" aria-labelledby=\"{id}-name\"><thead><tr>"));
    for column in &f.columns {
        out.push_str(&format!("<th scope=\"col\">{}</th>", escape(column)));
    }
    out.push_str("<th scope=\"col\">remove</th></tr></thead><tbody>");
    // A suggested line's page opens on the first cell left to fill (UI-34).
    let mut focus = f.autofocus;
    for (row, line) in lines.iter().copied().chain(std::iter::repeat_n("", blank)).enumerate() {
        let words = split_words(line, f.columns.len());
        out.push_str("<tr>");
        for (word, column) in f.columns.iter().enumerate() {
            let invalid =
                if wrong.iter().any(|(r, c)| *r == row + 1 && c.is_none_or(|c| c == word)) { " aria-invalid=\"true\"" } else { "" };
            let value = words.get(word).map(String::as_str).unwrap_or("");
            let unfilled = value == UNFILLED;
            let here = if focus && unfilled { " autofocus" } else { "" };
            focus &= here.is_empty();
            let named = format!("name=\"{key}.{row}.{word}\"");
            let label = format!("aria-label=\"{}, row {}\"{tied}{invalid}{here}", escape(column), row + 1);
            match f.column_choices.iter().find(|(at, _)| *at == word) {
                Some((_, choices)) => {
                    out.push_str(&format!("<td><select {named} {label}><option value=\"\"></option>"));
                    // A word typed by hand that is not a choice stays, so it is not lost.
                    let typed = (!value.is_empty() && !unfilled && !choices.iter().any(|c| c == value)).then_some(value);
                    for choice in choices.iter().map(String::as_str).chain(typed) {
                        let selected = if choice == value { " selected" } else { "" };
                        out.push_str(&format!("<option value=\"{0}\"{selected}>{0}</option>", escape(choice)));
                    }
                    out.push_str("</select></td>");
                }
                None if unfilled => {
                    out.push_str(&format!("<td><input type=\"text\" {named} value=\"\" placeholder=\"{UNFILLED}\" {label}></td>"))
                }
                None => out.push_str(&format!("<td><input type=\"text\" {named} value=\"{}\" {label}></td>", escape(value))),
            }
        }
        let remove = if line.is_empty() {
            String::new()
        } else {
            format!("<input type=\"checkbox\" name=\"{key}.{row}.remove\" value=\"on\" aria-label=\"Remove row {}\">", row + 1)
        };
        out.push_str(&format!("<td>{remove}</td></tr>"));
    }
    out.push_str("</tbody></table></div>");
    // What the rows and the box were drawn with (a suggested line too), so the server reads an edit as one change.
    out.push_str(&format!("<input type=\"hidden\" name=\"{key}.drawn\" value=\"{}\">", escape(&lines.join("\n"))));
}

/// The cells a problem names, as the jobs write them, rows counted from 1:
/// "Line 2: ...", "Lines 1, 3 and 4: ...", "Row 1, device address: ..."
/// (that column of row 1), "line 12 is ...". A row with no column named is
/// wrong as a whole (`None`).
pub(super) fn cells_named(problem: &str, columns: &[&str]) -> Vec<(usize, Option<usize>)> {
    let words: Vec<&str> = problem.split_whitespace().collect();
    let mut named = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let opens = ["line", "lines", "row", "rows"].iter().any(|w| words[at].eq_ignore_ascii_case(w));
        at += 1;
        if !opens {
            continue;
        }
        let mut rows = Vec::new();
        let mut last = "";
        while let Some(word) = words.get(at) {
            match word.trim_end_matches([':', ',', '.', ';']).parse::<usize>() {
                Ok(number) => rows.push(number),
                Err(_) if *word == "and" && !rows.is_empty() => {}
                Err(_) => break,
            }
            last = word;
            at += 1;
            if word.ends_with([':', '.', ';']) {
                break;
            }
        }
        // "Row 1, device address: ...": the words up to the colon name a column.
        let column = last.ends_with(',').then(|| {
            let end = words[at..].iter().position(|w| w.ends_with(':')).map_or(at, |end| at + end + 1);
            let said = words[at..end].join(" ");
            columns.iter().position(|c| said.trim_end_matches(':') == *c)
        });
        named.extend(rows.into_iter().map(|row| (row, column.flatten())));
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
