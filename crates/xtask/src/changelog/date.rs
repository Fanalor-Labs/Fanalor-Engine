//! A release heading's tail, ` — YYYY-MM-DD`: an em dash, then a date
//! that can be.

/// What is wrong with the text after `## [X]`, or `None` when it is
/// ` — YYYY-MM-DD` with a real date.
pub fn problem(tail: &str) -> Option<String> {
    let Some(date) = tail.strip_prefix(" — ") else {
        let dash = tail.trim_start().chars().next();
        return Some(match dash {
            Some(other @ ('-' | '–')) => format!("`{other}` where an em dash `—` goes"),
            _ => "no ` — YYYY-MM-DD` after it".to_owned(),
        });
    };
    if date.trim_end() != date {
        return Some("whitespace after the date".to_owned());
    }
    if !is_date(date) {
        return Some(format!("`{date}` is no YYYY-MM-DD date"));
    }
    None
}

/// Whether `date` is `YYYY-MM-DD` and a day the calendar has.
pub fn is_date(date: &str) -> bool {
    let number = |text: &str, len: usize| {
        (text.len() == len && text.bytes().all(|b| b.is_ascii_digit()))
            .then(|| text.parse::<u32>().ok())
            .flatten()
    };
    let parts: Vec<&str> = date.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return false;
    };
    let (Some(year), Some(month), Some(day)) = (number(year, 4), number(month, 2), number(day, 2))
    else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_real_date_after_an_em_dash_passes() {
        assert_eq!(problem(" — 2026-12-12"), None);
        assert_eq!(problem(" — 2028-02-29"), None, "a leap year");
    }

    #[test]
    fn each_wrong_tail_says_what_is_wrong() {
        let said = |tail: &str| problem(tail).expect("a problem");
        assert!(said(" - 2026-12-12").contains("em dash"));
        assert!(said(" – 2026-12-12").contains("em dash"), "an en dash");
        assert_eq!(said(" — 2026-12-12 "), "whitespace after the date");
        assert!(said(" — 2026-02-31").contains("no YYYY-MM-DD date"));
        assert!(said(" — 2026-02-29").contains("no YYYY-MM-DD date"));
        assert!(said(" — 2026-13-01").contains("no YYYY-MM-DD date"));
        assert!(said(" — 26-12-12").contains("no YYYY-MM-DD date"));
        assert!(said("").contains("no ` — YYYY-MM-DD`"));
    }
}
