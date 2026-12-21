//! Reviews past their dates: threat models and data inventories reviewed more than 12 months
//! ago, and Accepted threats past their review-by date (WALKDOCS-10, WALKDOCS-11, WALKDOCS-13).

use crate::report::OverdueReview;
use crate::tend::{is_date, split_frontmatter};

/// The documents whose ¦reviewed¦ date is checked.
pub const REVIEWED: [&str; 2] = ["docs/threat-model.md", "docs/data-inventory.md"];

/// The document at ¦path¦, when its ¦reviewed¦ date is more than 12 months before ¦today¦: before
/// the same day of the month a year earlier. A missing or unreadable date is left to tend.
pub fn overdue(path: &str, text: &str, today: &str) -> Option<OverdueReview> {
    let (front, ..) = split_frontmatter(text)?;
    let reviewed = front.lines().find_map(|line| {
        line.split_once(':')
            .filter(|(key, _)| *key == "reviewed")
            .map(|(_, value)| value.trim())
    })?;
    (is_date(reviewed) && reviewed < year_before(today).as_str()).then(|| OverdueReview {
        path: path.to_string(),
        threat: None,
        date: reviewed.to_string(),
    })
}

/// Each Accepted threat in the threat model at ¦path¦ whose review-by date is before ¦today¦.
pub fn accepted(path: &str, text: &str, today: &str) -> Vec<OverdueReview> {
    crate::threats::accepted(text)
        .into_iter()
        .filter(|(_, date)| is_date(date) && date.as_str() < today)
        .map(|(threat, date)| OverdueReview {
            path: path.to_string(),
            threat: Some(threat),
            date,
        })
        .collect()
}

/// ¦today¦, ¦YYYY-MM-DD¦, a year earlier, as text that compares as dates do: 2025-02-29 from
/// 2026-02-29 doesn't exist, but sorts between the 28th and March.
fn year_before(today: &str) -> String {
    match today.split_once('-') {
        Some((year, rest)) => match year.parse::<u32>() {
            Ok(year) => format!("{:04}-{rest}", year.saturating_sub(1)),
            Err(_) => today.to_string(),
        },
        None => today.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = "---
reviewed: 2026-06-01
---

# Threat model

## Threats

| ID | Threat | Type | Countered by | Strength |
| :--- | :--- | :--- | :--- | :--- |
| THREAT-1 | A key leaks. | security | VAULT-1 | strong |
| THREAT-2 | Logs leak. | privacy | Accepted: logs stay local; by Grey; review by 2026-12-01 | weak |
| THREAT-3 | Clocks drift. | safety | ¦Accepted: rare; by Grey; review by 2026-12-22¦ | weak |
";

    fn dated(date: &str) -> String {
        format!("---\nreviewed: {date}\n---\n\n# Data inventory\n")
    }

    #[test]
    fn reviews_older_than_12_months_are_reported() {
        let path = "docs/data-inventory.md";
        let found =
            |date: &str, today: &str| overdue(path, &dated(date), today).map(|review| review.date);
        assert_eq!(
            found("2025-12-21", "2026-12-22"),
            Some("2025-12-21".to_string())
        );
        assert_eq!(found("2025-12-22", "2026-12-22"), None);
        assert_eq!(
            found("2024-02-29", "2025-03-01"),
            Some("2024-02-29".to_string())
        );
        assert_eq!(found("2024-02-29", "2025-02-28"), None);
        assert_eq!(
            found("2027-02-28", "2028-02-29"),
            Some("2027-02-28".to_string())
        );
        assert_eq!(
            overdue(path, &dated("2020-01-01"), "2026-12-22"),
            Some(OverdueReview {
                path: path.into(),
                threat: None,
                date: "2020-01-01".into()
            })
        );
    }

    #[test]
    fn accepted_threats_past_review_are_reported() {
        let model = MODEL.replace('¦', "`");
        assert_eq!(
            accepted("docs/threat-model.md", &model, "2026-12-22"),
            [OverdueReview {
                path: "docs/threat-model.md".into(),
                threat: Some("THREAT-2".into()),
                date: "2026-12-01".into(),
            }]
        );
        assert_eq!(
            accepted("docs/threat-model.md", &model, "2026-12-23").len(),
            2
        );
        assert_eq!(accepted("docs/threat-model.md", &model, "2026-12-01"), []);
    }

    #[test]
    fn unreadable_dates_are_left_to_tend() {
        let path = "docs/threat-model.md";
        for text in [
            dated("2020-13-01"),
            dated("someday"),
            dated(""),
            "# No frontmatter\n".to_string(),
            "---\nowner: Grey\n---\n".to_string(),
        ] {
            assert_eq!(overdue(path, &text, "2026-12-22"), None, "{text}");
        }
        let broken = MODEL
            .replace("review by 2026-12-01", "review by soon")
            .replace("review by 2026-12-22", "review by 2026-02-30");
        assert_eq!(accepted(path, &broken, "2030-01-01"), []);
        let missing = MODEL.replace("; review by 2026-12-01", "");
        assert_eq!(accepted(path, &missing, "2026-12-22"), []);
    }
}
