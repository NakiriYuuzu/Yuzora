//! Transcript and menu primitives shared verbatim with the standalone Kani proofs.

pub fn clip(s: &str, n: usize) -> String {
    // No more characters than bytes: most text is short enough without counting them.
    if s.len() <= n {
        return s.to_string();
    }
    match s.char_indices().nth(n) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// Milliseconds since 1970 for a UTC "YYYY-MM-DDTHH:MM:SS[.fff]Z", any one-character
/// separators (pi names files "2026-12-08T15-07-19-275Z").
pub fn utc_ms(s: &str) -> Option<u64> {
    let groups: Vec<&str> = s.split(|c: char| !c.is_ascii_digit()).filter(|g| !g.is_empty()).collect();
    if groups.len() < 6 || groups[0].len() != 4 {
        return None;
    }
    let n: Vec<i64> = groups[..6].iter().map(|g| g.parse().ok()).collect::<Option<_>>()?;
    let frac_ms = groups.get(6).map_or(0, |g| {
        let g: String = g.chars().chain(std::iter::repeat('0')).take(3).collect();
        g.parse::<i64>().unwrap_or(0)
    });
    ms_since_1970(&n, frac_ms)
}

/// The milliseconds a time's fields (year, month, day, hour, minute, second) name.
pub(crate) fn ms_since_1970(n: &[i64], frac_ms: i64) -> Option<u64> {
    // Out of range is not a time, and would overflow the sum below.
    if !(1..=12).contains(&n[1]) || !(1..=31).contains(&n[2]) || n[3] > 23 || n[4] > 59 || n[5] > 60 {
        return None;
    }
    let days = days_from_civil(n[0], n[1], n[2]);
    let secs = days * 86_400 + n[3] * 3600 + n[4] * 60 + n[5];
    u64::try_from(secs * 1000 + frac_ms).ok()
}

// Howard Hinnant's days_from_civil.
pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn strip_number(s: &str) -> &str {
    let t = s.trim_start();
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        let after = &t[digits..];
        if let Some(r) = after.strip_prefix('.').or_else(|| after.strip_prefix(')'))
            && r.starts_with(' ')
        {
            return r.trim_start();
        }
    }
    t
}
