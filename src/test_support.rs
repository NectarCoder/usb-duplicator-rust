//! Reads the expected outputs that were recorded from the Java version.

/// Splits a fixture file into rows of unescaped, tab-separated fields.
pub fn rows(tsv: &str) -> Vec<Vec<String>> {
    tsv.lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t').map(unescape).collect())
        .collect()
}

fn unescape(field: &str) -> String {
    let mut chars = field.chars();
    let mut text = String::new();
    while let Some(c) = chars.next() {
        text.push(match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('r') => '\r',
                Some('t') => '\t',
                Some(other) => other,
                None => panic!("fixture ends with a lone backslash"),
            },
            other => other,
        });
    }
    text
}
