//! A game's package name made from its title as the user types it:
//! `Mi Juego` is `mi-juego`, `Feudo` is `feudo`. The rule the package must
//! then follow is the template's ([`Generator::check_request`]), not this
//! file's.

use super::{Dimension, Generator, NewProject};

/// The package name `title` makes: lower case, accents taken off (`é` is
/// `e`, `ß` is `ss`), whitespace and `_` a dash, any other character a
/// package cannot hold dropped, runs of dashes one, none at either end.
/// Empty when nothing in `title` is a letter or digit it can use.
pub fn package_name(title: &str) -> String {
    let mut package = String::with_capacity(title.len());
    for c in title.chars().flat_map(char::to_lowercase) {
        if c.is_whitespace() || c == '_' || c == '-' {
            if !package.is_empty() && !package.ends_with('-') {
                package.push('-');
            }
        } else if c.is_ascii_lowercase() || c.is_ascii_digit() {
            package.push(c);
        } else if let Some(plain) = unaccented(c) {
            package.push_str(plain);
        }
    }
    let trimmed = package.trim_end_matches('-').len();
    package.truncate(trimmed);
    package
}

/// The title to give the template for `title`, whose package is
/// `package`: none when the user typed the package name itself, so the
/// template names the game as `new-game` without `--title` does (`my-game`
/// is `My Game`).
pub fn given_title(title: &str, package: &str) -> Option<String> {
    let title = title.trim();
    (title != package).then(|| title.to_owned())
}

/// The package `title` makes for a `dimension` game, or exactly why it
/// cannot be one: nothing typed, nothing usable in it, or what the
/// template refuses in the package or the title (`generator`'s reason).
pub fn check_title(
    generator: &dyn Generator,
    title: &str,
    dimension: Dimension,
) -> Result<String, String> {
    if title.trim().is_empty() {
        return Err("type the game's name".to_owned());
    }
    let package = package_name(title);
    if package.is_empty() {
        return Err(format!(
            "{:?} has no letter or digit to make a package name of",
            title.trim()
        ));
    }
    let request = NewProject {
        title: given_title(title, &package),
        name: package,
        dimension,
        parent: std::path::PathBuf::new(),
        engine: crate::engine::EngineSource::Path(std::path::PathBuf::new()),
    };
    generator.check_request(&request)?;
    Ok(request.name)
}

/// `c`, a lower-case letter, without its accent: the Latin letters a
/// title in a European language is written with.
fn unaccented(c: char) -> Option<&'static str> {
    const TABLE: &[(&str, &str)] = &[
        ("àáâãäåāăą", "a"),
        ("æ", "ae"),
        ("çćĉċč", "c"),
        ("ďđð", "d"),
        ("èéêëēĕėęě", "e"),
        ("ĝğġģ", "g"),
        ("ĥħ", "h"),
        ("ìíîïĩīĭįı", "i"),
        ("ĵ", "j"),
        ("ķ", "k"),
        ("ĺļľŀł", "l"),
        ("ñńņňŉ", "n"),
        ("òóôõöøōŏő", "o"),
        ("œ", "oe"),
        ("ŕŗř", "r"),
        ("śŝşš", "s"),
        ("ß", "ss"),
        ("ţťŧ", "t"),
        ("þ", "th"),
        ("ùúûüũūŭůűų", "u"),
        ("ŵ", "w"),
        ("ýÿŷ", "y"),
        ("źżž", "z"),
    ];
    TABLE
        .iter()
        .find(|(accented, _)| accented.contains(c))
        .map(|(_, plain)| *plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::EngineTemplate;

    #[test]
    fn titles_make_6_package_names() {
        let cases = [
            ("Feudo", "feudo"),
            ("Mi Juego", "mi-juego"),
            ("  Él_Niño -- Größe  ", "el-nino-grosse"),
            ("Tom's Game!", "toms-game"),
            ("my-game", "my-game"),
            ("Ça va, Œuvre", "ca-va-oeuvre"),
        ];
        for (title, package) in cases {
            assert_eq!(package_name(title), package, "{title:?}");
        }
        assert_eq!(package_name("¿¡!?"), "", "nothing usable");
    }

    #[test]
    fn a_typed_package_name_gives_no_title_and_any_other_title_is_kept() {
        assert_eq!(given_title("my-game", "my-game"), None);
        assert_eq!(
            given_title(" Mi Juego ", "mi-juego"),
            Some("Mi Juego".to_owned())
        );
    }

    #[test]
    fn feudo_is_taken_and_5_titles_are_refused_each_with_its_reason() {
        let template = EngineTemplate;
        assert_eq!(
            check_title(&template, "Feudo", Dimension::D2),
            Ok("feudo".to_owned())
        );
        let refused = |title: &str| check_title(&template, title, Dimension::D2).expect_err(title);
        assert_eq!(refused("   "), "type the game's name");
        assert_eq!(
            refused("¿?"),
            "\"¿?\" has no letter or digit to make a package name of"
        );
        assert!(
            refused("2048 Remake").contains("starting with a letter"),
            "the template's own rule: {}",
            refused("2048 Remake")
        );
        assert!(
            refused("Core").contains("`core`"),
            "a name the engine takes, with what takes it: {}",
            refused("Core")
        );
        assert!(
            refused("A {{game}}").contains("placeholders"),
            "the template's title rule: {}",
            refused("A {{game}}")
        );
    }
}
