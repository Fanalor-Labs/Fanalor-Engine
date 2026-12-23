//! A string with places for values: `{name}` in a table's string, filled
//! in by the code that shows it.

/// `template` with each `{name}` among `values` replaced by its value:
/// `fill("{bus} {percent}%", &[("bus", "Música"), ("percent", "80")])` is
/// `Música 80%`. A translation moves the places where its language wants
/// them, or leaves one out. A `{…}` naming no value — or a brace with no
/// partner — stays as written, so a typo shows where it is; a value is put
/// in as it is, never filled again.
///
/// Unreal's `FText::Format` named arguments, without the plural and gender
/// rules: what the engine's own strings need (the options screen's), and
/// what a game's code can use for its own.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        filled.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let named = after.find('}').and_then(|close| {
            let name = &after[..close];
            values
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value, close))
        });
        match named {
            Some((value, close)) => {
                filled.push_str(value);
                rest = &after[close + 1..];
            }
            None => {
                filled.push('{');
                rest = after;
            }
        }
    }
    filled.push_str(rest);
    filled
}

#[cfg(test)]
mod tests {
    use super::fill;

    #[test]
    fn places_are_filled_by_name_in_any_order() {
        let values = [("bus", "Música"), ("percent", "80")];
        assert_eq!(fill("{bus} {percent}%", &values), "Música 80%");
        assert_eq!(fill("{percent} % — {bus}", &values), "80 % — Música");
        assert_eq!(fill("{bus}, {bus}", &values), "Música, Música");
        assert_eq!(fill("no places", &values), "no places");
        assert_eq!(fill("", &values), "");
    }

    #[test]
    fn what_names_no_value_stays_as_written() {
        let values = [("action", "Saltar")];
        assert_eq!(fill("{acton}: {action}", &values), "{acton}: Saltar");
        assert_eq!(fill("{action", &values), "{action");
        assert_eq!(fill("} {action} {", &values), "} Saltar {");
        assert_eq!(fill("{{action}}", &values), "{Saltar}");
        assert_eq!(
            fill("{action}", &[("action", "{action}")]),
            "{action}",
            "a value is not filled again"
        );
    }
}
