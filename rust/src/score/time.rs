//! Reading the dates that the sources send. All times are milliseconds since 1970.

/// Reads `2026-12-27T13:30Z`, `2026-12-27T13:30:00+05:30` and similar.
pub fn parse(text: &str) -> Option<i64> {
    let text = text.trim();
    let (date, rest) = text.split_at_checked(10)?;
    let mut d = date.split('-');
    let mut part = || d.next()?.parse::<i64>().ok();
    let (year, month, day) = (part()?, part()?, part()?);
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let mut minutes = days(year, month, day) * 24 * 60;
    let mut seconds = 0.0;
    if let Some(clock) = rest.strip_prefix(['T', 't', ' ']) {
        let end = clock.find(['Z', 'z', '+', '-']).unwrap_or(clock.len());
        let (clock, zone) = clock.split_at(end);
        let mut t = clock.split(':');
        let (h, m) = (t.next()?.parse::<i64>().ok()?, t.next().unwrap_or("0").parse::<i64>().ok()?);
        seconds = t.next().unwrap_or("0").parse::<f64>().ok()?;
        if !(0..=24).contains(&h) || !(0..60).contains(&m) || !(0.0..=60.0).contains(&seconds) {
            return None;
        }
        minutes += h * 60 + m;
        let zone = zone.trim();
        if let Some(offset) = zone.strip_prefix(['+', '-']) {
            let digits: String = offset.chars().filter(char::is_ascii_digit).collect();
            let n: i64 = digits.get(..4)?.parse().ok()?;
            let away = n / 100 * 60 + n % 100;
            minutes += if zone.starts_with('-') { away } else { -away };
        }
    }
    Some(minutes * 60_000 + (seconds * 1000.0) as i64)
}

/// Reads the date of an HTTP header: `Sun, 27 Dec 2026 13:30:00 GMT`.
pub fn parse_http(text: &str) -> Option<i64> {
    const MONTHS: &str = "janfebmaraprmayjunjulaugsepoctnovdec";
    let words: Vec<&str> = text.split_whitespace().collect();
    let [_, day, month, year, clock, ..] = words[..] else { return None };
    let month = MONTHS.find(&month.to_lowercase().get(..3)?.to_string()).filter(|i| i % 3 == 0)? / 3 + 1;
    parse(&format!("{year}-{month:02}-{day:0>2}T{clock}Z"))
}

/// Days from 1 January 1970 to this date.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let shifted = (month + 9) % 12; // March is 0, so the leap day comes last
    365 * y + y / 4 - y / 100 + y / 400 + (153 * shifted + 2) / 5 + day - 1 - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_form_the_sources_use() {
        let t = 1_798_378_200_000; // 27 Dec 2026, 13:30 UTC
        assert_eq!(parse("2026-12-27T13:30Z"), Some(t));
        assert_eq!(parse("2026-12-27T13:30:00+00:00"), Some(t));
        assert_eq!(parse("2026-12-27T19:00:00.000+05:30"), Some(t));
        assert_eq!(parse("2026-12-27T08:30:00-0500"), Some(t));
        assert_eq!(parse_http("Sun, 27 Dec 2026 13:30:00 GMT"), Some(t));
        assert_eq!(parse("1970-01-01"), Some(0));
        assert_eq!(parse("2024-02-29T00:00Z"), Some(1_709_164_800_000));
    }

    #[test]
    fn odd_dates_are_none() {
        for t in [
            "",
            "soon",
            "2026-13-01",
            "2026-12-27T",
            "2026-12-27T99:00Z",
            "2026-12-27T13:30+5",
            "ééééééééééé",
            "0000-00-00",
        ] {
            assert_eq!(parse(t), None, "{t}");
        }
        assert_eq!(parse_http("120"), None);
        assert_eq!(parse_http("a é éé éé é"), None);
    }
}
