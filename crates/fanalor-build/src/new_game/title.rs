//! What a game's title may hold: the templates write it as it is.

/// Refuses a title a template cannot hold as it is: one with a line break
/// or another control character (it is a window's title and a line of
/// the README), or with `{{` or `}}`, which the templates' placeholders
/// are made of.
pub(super) fn refuses(title: &str) -> Result<(), String> {
    if title.trim().is_empty() {
        return Err("the title is empty".into());
    }
    if title.chars().any(char::is_control) {
        return Err(format!(
            "the title {title:?} has a line break or another control character: one line of text, please"
        ));
    }
    if title.contains("{{") || title.contains("}}") {
        return Err(format!(
            "the title {title:?} has `{{{{` or `}}}}`, which the templates' placeholders are made of"
        ));
    }
    Ok(())
}
