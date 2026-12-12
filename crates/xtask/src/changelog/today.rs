//! Today's date, for a release made today: the system clock in UTC as
//! `YYYY-MM-DD`.

/// Today's date in UTC; an error when the clock is before 1970.
pub fn today() -> Result<String, String> {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| {
            format!("the system clock is before 1970 ({error}): pass --date YYYY-MM-DD")
        })?;
    Ok(civil(since.as_secs() / 86_400))
}

/// The `YYYY-MM-DD` of `days` after 1970-01-01: Howard Hinnant's
/// `civil_from_days`, for days on or after the epoch.
fn civil(days: u64) -> String {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::super::date::is_date;
    use super::*;

    #[test]
    fn days_since_the_epoch_are_calendar_dates() {
        assert_eq!(civil(0), "1970-01-01");
        assert_eq!(civil(59), "1970-03-01");
        assert_eq!(civil(11_016), "2000-02-29");
        assert_eq!(civil(20_799), "2026-12-12");
        assert_eq!(civil(20_818), "2026-12-31");
        assert_eq!(civil(20_819), "2027-01-01");
        assert!(is_date(&today().expect("a clock after 1970")));
    }
}
