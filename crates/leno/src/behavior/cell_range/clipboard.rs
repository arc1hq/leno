// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
pub(super) fn append(out: &mut String, value: &str) {
    if value.contains(['\t', '\n', '\r', '"']) {
        out.push('"');
        for ch in value.chars() {
            if ch == '"' {
                out.push('"');
            }
            out.push(ch);
        }
        out.push('"');
    } else {
        out.push_str(value);
    }
}

pub fn cells_to_text<S: AsRef<str>>(rows: &[impl AsRef<[S]>]) -> String {
    let mut out = String::new();
    for (row, cells) in rows.iter().enumerate() {
        if row > 0 {
            out.push('\n');
        }
        for (col, value) in cells.as_ref().iter().enumerate() {
            if col > 0 {
                out.push('\t');
            }
            append(&mut out, value.as_ref());
        }
    }
    out
}

pub fn text_to_cells(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.next_if_eq(&'"').is_some() => cell.push('"'),
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            '\t' if !quoted => row.push(std::mem::take(&mut cell)),
            '\r' | '\n' if !quoted => {
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            _ => cell.push(ch),
        }
    }
    if rows.is_empty() || !row.is_empty() || !cell.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}
