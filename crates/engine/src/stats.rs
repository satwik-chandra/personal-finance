//! Merchant-key normalisation, Python-compatible statistics and number
//! formatting. These mirror the Python pipeline bit-for-bit where they feed
//! user-visible text (insights, recurring reasons).

use regex::Regex;
use std::sync::LazyLock;

/// Normalise a Description into a merchant key for recurring detection:
/// lowercase, strip, drop parenthesised refs, drop "at <location>" tails,
/// drop trailing reference codes/digits, collapse whitespace.
pub fn normalise_merchant(desc: &str) -> String {
    static RE_PAREN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\s*\([^)]*\)\s*").unwrap());
    static RE_AT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\s+at\s+[a-z0-9]+.*$").unwrap());
    static RE_CODE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\s+\*?[a-z]*\d[\w\-\/]*$").unwrap());
    static RE_DIGITS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\s+\d[\d\s\-\/]*$").unwrap());
    static RE_WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

    let s = desc.to_lowercase().trim().to_string();
    let s = RE_PAREN.replace_all(&s, " ");
    let s = RE_AT.replace(&s, "");
    let s = RE_CODE.replace(&s, "");
    let s = RE_DIGITS.replace(&s, "");
    let s = RE_WS.replace_all(&s, " ");
    s.trim().to_string()
}

/// Median; even-length lists average the middle pair (Python statistics.median).
pub fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Sum floats via explicit fold. Deliberately NOT `Iterator::sum()`:
/// on this toolchain (rustc 1.99 x86_64-pc-windows-gnu) `sum::<f64>()`
/// returns **-0.0 for empty iterators** while `fold(0.0, +)` returns +0.0
/// (verified empirically) — negative zero leaks into the payload and then
/// into insight text ("−0.0%" where Python prints "0.0%"). Non-empty
/// sums are identical either way.
pub fn sum_f64<I: IntoIterator<Item = f64>>(iter: I) -> f64 {
    iter.into_iter().fold(0.0, |a, b| a + b)
}

pub fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    sum_f64(values.iter().copied()) / values.len() as f64
}
/// Population standard deviation (Python statistics.pstdev).
pub fn pstdev(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let m = mean(values);
    (sum_f64(values.iter().map(|x| (x - m) * (x - m))) / values.len() as f64).sqrt()
}

/// Python `round(x)` to an integer value: ties round to EVEN. Only exact
/// binary halves (representable n.5) can tie, so fract()==0.5 is a reliable
/// test. Returns the rounded value as f64.
pub fn py_round_i(x: f64) -> f64 {
    let f = x.fract();
    if (f - 0.5).abs() < f64::EPSILON || (f + 0.5).abs() < f64::EPSILON {
        // exact tie: pick the even neighbour
        let lower = x.floor();
        let upper = x.ceil();
        if (lower as i64) % 2 == 0 {
            lower
        } else {
            upper
        }
    } else {
        x.round()
    }
}

/// Python `round(x, digits)` for digits in 0..=2: decimal rounding of the
/// true binary value. Exact decimal ties cannot occur for digits>0 (an
/// n+0.5*10^-d boundary is not binary-representable), so correct rounding
/// via formatting matches Python. digits=0 delegates to py_round_i.
pub fn py_round(x: f64, digits: u32) -> f64 {
    match digits {
        0 => py_round_i(x),
        1 => format!("{x:.1}").parse().unwrap_or(x),
        2 => format!("{x:.2}").parse().unwrap_or(x),
        _ => x,
    }
}

/// Python f"{v:,.0f} €" — comma thousands, no decimals, NBSP before €.
pub fn fmt_eur(v: f64) -> String {
    format!("{}\u{a0}€", thousands(py_round_i(v)))
}

/// Python f"{v:,.{d}f}" — comma thousands with d decimals.
pub fn thousands(v: f64) -> String {
    let neg = v < 0.0;
    let s = format!("{:.0}", v.abs());
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    let bytes = s.as_bytes();
    for (i, c) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*c as char);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

/// "2026-01" → "Jan 2026".
pub fn month_label(mk: &str) -> String {
    const NAMES: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (y, m) = mk.split_once('-').unwrap_or((mk, "1"));
    let idx: usize = m.parse().unwrap_or(1);
    format!("{} {}", NAMES[idx.saturating_sub(1).min(11)], y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises_merchant_keys() {
        assert_eq!(normalise_merchant("Pinergy"), "pinergy");
        assert_eq!(normalise_merchant("Tesco (2180)"), "tesco");
        assert_eq!(normalise_merchant("ATM Withdrawal at D512 02aib Banklin"), "atm withdrawal");
        assert_eq!(normalise_merchant("Card *1234"), "card");
        assert_eq!(normalise_merchant("Google One 12 34"), "google one");
        assert_eq!(normalise_merchant("  Spar   Extra "), "spar extra");
    }

    #[test]
    fn rounds_like_python() {
        assert_eq!(py_round_i(22.5), 22.0); // half to even
        assert_eq!(py_round_i(23.5), 24.0);
        assert_eq!(py_round_i(-22.5), -22.0);
        assert_eq!(py_round_i(2.4), 2.0);
        assert_eq!(py_round_i(2.6), 3.0);
        assert_eq!(py_round(2.675, 2), 2.67); // binary value is below the tie
        assert_eq!(py_round(1234.567, 2), 1234.57);
    }

    #[test]
    fn formats_eur_like_python() {
        assert_eq!(fmt_eur(2561.0), "2,561\u{a0}€");
        assert_eq!(fmt_eur(4870.61), "4,871\u{a0}€"); // ,.0f rounds 4,870.61 → 4,871
        assert_eq!(fmt_eur(-50.0), "-50\u{a0}€");
    }

    #[test]
    fn stats_match_python() {
        assert_eq!(median(&[1.0, 2.0, 3.0, 4.0]), 2.5);
        assert_eq!(median(&[1.0, 3.0, 2.0]), 2.0);
        assert_eq!(mean(&[1.0, 2.0, 3.0, 4.0]), 2.5);
        assert!((pstdev(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]) - 2.0).abs() < 1e-12);
    }

    #[test]
    fn labels_months() {
        assert_eq!(month_label("2026-01"), "Jan 2026");
        assert_eq!(month_label("2026-12"), "Dec 2026");
    }
}
