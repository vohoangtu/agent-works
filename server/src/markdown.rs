//! The little Markdown reading that Studio needs to check agent-written documents.

/// The lower-cased title of a `## ` heading, without any leading number.
pub(crate) fn section_title(line: &str) -> Option<String> {
    let title = line
        .strip_prefix("## ")?
        .trim_start_matches(|ch: char| ch.is_ascii_digit() || matches!(ch, '.' | ')' | ' '));
    Some(title.trim().to_lowercase())
}

/// The required section that a heading title stands for.
pub(crate) fn find_section<'a>(title: &str, names: &[&'a str]) -> Option<&'a str> {
    names
        .iter()
        .copied()
        .find(|name| title.starts_with(&name.to_lowercase()))
}
