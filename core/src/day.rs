//! Days as numbers, counted from 1 January 1970.

use alloc::string::String;
/// Reads `2026-12-28`, also at the start of `2026-12-28T10:00:00Z`. A day that does not exist gives `None`.
pub fn read(text: &str) -> Option<i64> {
    let [y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2, rest @ ..] = text.as_bytes() else { return None };
    if !matches!(rest, [] | [b'T', ..]) {
        return None;
    }
    let number = |digits: &[u8]| digits.iter().try_fold(0i64, |n, c| c.is_ascii_digit().then(|| n * 10 + i64::from(c - b'0')));
    let (y, m, d) = (number(&[*y1, *y2, *y3, *y4])?, number(&[*m1, *m2])?, number(&[*d1, *d2])?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let n = count(y, m, d);
    text.starts_with(write(n).as_str()).then_some(n) // 30 February comes back as 2 March
}

/// Exactly ten signs and nothing after them, as in the list.
pub fn exact(text: &str) -> bool {
    text.len() == 10 && read(text).is_some()
}

fn count(y: i64, m: i64, d: i64) -> i64 {
    // The year starts in March, so that the odd day is the last one.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let of_era = y.rem_euclid(400);
    let of_year = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

pub fn write(n: i64) -> String {
    let z = n + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let mp = (5 * of_year + 2) / 153;
    let d = of_year - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = year + era * 400 + i64::from(m <= 2);
    let mut s = String::with_capacity(10);
    for (value, places) in [(y, 1000), (m, 10), (d, 10)] {
        if !s.is_empty() {
            s.push('-');
        }
        let mut place = places;
        while place > 0 {
            s.push((b'0' + (value / place % 10) as u8) as char);
            place /= 10;
        }
    }
    s
}
