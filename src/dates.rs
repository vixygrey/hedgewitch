//! Dates as the report and notes write them, in UTC, without a date library.

/// Seconds since 1970-01-01, now.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Today's date in UTC, as `YYYY-MM-DD`.
pub fn today() -> String {
    date(now())
}

/// The UTC date of `seconds` since 1970-01-01, as `YYYY-MM-DD`.
pub fn date(seconds: u64) -> String {
    civil(seconds / 86_400)
}

/// The date `days` days after 1970-01-01, by Howard Hinnant's civil_from_days.
fn civil(days: u64) -> String {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_utc_days() {
        assert_eq!(civil(0), "1970-01-01");
        assert_eq!(civil(11_016), "2000-02-29");
        assert_eq!(civil(20_802), "2026-12-15");
        assert_eq!(date(1_797_089_183), "2026-12-12");
    }
}
