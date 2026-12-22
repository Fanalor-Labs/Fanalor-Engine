//! A game's package name made from its title as the user types it:
//! `Mi Juego` is `mi-juego`, `Feudo` is `feudo`. The rule the package must
//! then follow is the template's ([`Generator::check_request`]), not this
//! file's.

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

use super::{Dimension, Generator, NewProject};

/// The package name `title` makes: its compatibility decomposition (NFKD:
/// `ﬁ` is `fi`, `Ⓐ` is `A`, a full-width `１` is `1`, `é` is `e` and an
/// accent), accents dropped, lower case; a Latin letter that does not
/// decompose (`æ`, `ø`, `ß`, `ł`, …) spelt in a–z; every other letter
/// (Cyrillic, Greek, kana, …) dropped; an apostrophe dropped (`Tom's` is
/// `toms`); any other character — a space, `_`, `.`, `:`, a dash — a
/// dash; runs of dashes one, none at either end. Empty when nothing in
/// `title` is a Latin letter or a digit.
pub fn package_name(title: &str) -> String {
    let mut package = String::with_capacity(title.len());
    let lowered = title
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase);
    for c in lowered {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            package.push(c);
        } else if let Some(plain) = unaccented(c) {
            package.push_str(plain);
        } else if c.is_alphanumeric() || is_apostrophe(c) {
            // A letter a package cannot spell, or a word's apostrophe.
        } else if !package.is_empty() && !package.ends_with('-') {
            package.push('-');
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

/// The package for a `dimension` game titled `title` — `typed` when the
/// user typed one, else the one `title` makes — or exactly why it cannot
/// be one: nothing typed, no Latin letter or digit in the title, or what
/// the template refuses in the package or the title (`generator`'s
/// reason).
pub fn check_title(
    generator: &dyn Generator,
    title: &str,
    typed: Option<&str>,
    dimension: Dimension,
) -> Result<String, String> {
    if title.trim().is_empty() {
        return Err("type the game's name".to_owned());
    }
    let package = typed.map_or_else(|| package_name(title), |p| p.trim().to_owned());
    if package.is_empty() {
        return Err(format!(
            "{:?} has no Latin letter (a–z) or digit to make a package name of: type one in Package, under Advanced",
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
    generator
        .check_request(&request)
        .map_err(|why| match typed {
            Some(_) => why,
            None => format!(
                "{why} (`{}` is made from the name: type another in Package, under Advanced)",
                request.name
            ),
        })?;
    Ok(request.name)
}

/// An apostrophe inside a word: `'`, `’`, `ʼ`.
fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}' | '\u{02BC}')
}

/// `c`, a lower-case Latin letter NFKD leaves whole, in a–z.
fn unaccented(c: char) -> Option<&'static str> {
    Some(match c {
        'æ' => "ae",
        'œ' => "oe",
        'ø' => "o",
        'ß' => "ss",
        'đ' | 'ð' => "d",
        'ł' => "l",
        'þ' => "th",
        'ı' => "i",
        'ŋ' => "ng",
        'ħ' => "h",
        'ŧ' => "t",
        'ĸ' => "k",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::EngineTemplate;

    #[test]
    fn titles_make_20_package_names() {
        let cases = [
            ("Feudo", "feudo"),
            ("Mi Juego", "mi-juego"),
            ("  Él_Niño -- Größe  ", "el-nino-grosse"),
            ("Tom's Game!", "toms-game"),
            ("Tom’s Game", "toms-game"),
            ("my-game", "my-game"),
            ("Ça va, Œuvre", "ca-va-oeuvre"),
            ("Ørsted Łódź Þing", "orsted-lodz-thing"),
            ("ﬁnal ﬂight", "final-flight"),
            ("ǅemal", "dzemal"),
            ("Ĳssel", "ijssel"),
            ("Ⓐbc", "abc"),
            ("１２３ abc", "123-abc"),
            ("Feudo.Rey", "feudo-rey"),
            ("Feudo:Rey", "feudo-rey"),
            ("A–B", "a-b"),
            ("Игра 2", "2"),
            ("Игра", ""),
            ("ゲーム", ""),
            ("Ἀθήνα", ""),
        ];
        for (title, package) in cases {
            assert_eq!(package_name(title), package, "{title:?}");
        }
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
    fn feudo_is_taken_and_7_titles_are_refused_each_with_its_reason() {
        let template = EngineTemplate;
        let check = |title: &str| check_title(&template, title, None, Dimension::D2);
        assert_eq!(check("Feudo"), Ok("feudo".to_owned()));
        let refused = |title: &str| check(title).expect_err(title);
        assert_eq!(refused("   "), "type the game's name");
        for title in ["Игра", "ゲーム", "¿?"] {
            assert_eq!(
                refused(title),
                format!("{title:?} has no Latin letter (a–z) or digit to make a package name of: type one in Package, under Advanced"),
            );
        }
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

    #[test]
    fn a_typed_package_keeps_a_title_no_package_can_be_made_of() {
        let template = EngineTemplate;
        assert_eq!(
            check_title(&template, "Игра", Some(" igra "), Dimension::D2),
            Ok("igra".to_owned())
        );
        let made = check_title(&template, "Игра 2", None, Dimension::D2)
            .expect_err("a package starting with a digit");
        assert!(
            made.contains("starting with a letter") && made.contains("`2` is made from the name"),
            "{made}"
        );
        let typed = check_title(&template, "Игра 2", Some("2"), Dimension::D2)
            .expect_err("a package starting with a digit");
        assert!(typed.contains("starting with a letter"), "{typed}");
        assert!(!typed.contains("made from the name"), "{typed}");
    }
}
