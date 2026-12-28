// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Numbers as people read and type them.

/// `v` with grouped thousands; money leads with its sign.
pub fn show(v: f64, decimals: u8, suffix: &str) -> String {
    let s = format!("{:.*}", usize::from(decimals), v.abs());
    let (whole, part) = s.split_once('.').map_or((s.as_str(), None), |(a, b)| (a, Some(b)));
    let mut out = String::new();
    for (i, d) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(d);
    }
    if let Some(p) = part {
        out.push('.');
        out.push_str(p);
    }
    // A rounded-away minus ("-0") is just zero.
    let sign = if v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') { "-" } else { "" };
    match suffix {
        "$" => format!("{sign}${out}"),
        _ => format!("{sign}{out}{suffix}"),
    }
}

/// The number `text` says: commas are ignored, `k` and `m` multiply.
pub fn read(text: &str) -> Option<f64> {
    let t: String = text.chars().filter(|c| !matches!(c, ',' | ' ' | '$')).collect::<String>().to_lowercase();
    let (t, by) = match t.strip_suffix('k') {
        Some(t) => (t.to_owned(), 1e3),
        None => match t.strip_suffix('m') {
            Some(t) => (t.to_owned(), 1e6),
            None => (t, 1.0),
        },
    };
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-')) {
        return None;
    }
    t.parse::<f64>().ok().map(|v| v * by).filter(|v| v.is_finite())
}

/// The lowest and highest digit of a number row, as powers of ten.
pub fn places(min: f64, max: f64, decimals: u8) -> (i32, i32) {
    let top = min.abs().max(max.abs()).max(1.0);
    // The nudge keeps an exact power of ten from falling a digit short.
    (-i32::from(decimals), (top.log10() + 1e-9).floor() as i32)
}

/// `v` written with the digit at `place` in it, and where that digit is.
pub fn at_place(v: f64, decimals: u8, place: i32) -> (String, usize) {
    let s = format!("{:.*}", usize::from(decimals), v.abs());
    let (whole, part) = s.split_once('.').unwrap_or((&s, ""));
    let whole = format!("{whole:0>0$}", place.max(0) as usize + 1);
    let mut out = String::from(if v < 0.0 { "-" } else { "" });
    let mut at = 0;
    for (i, d) in whole.chars().enumerate() {
        let left = whole.len() - i;
        if i > 0 && left % 3 == 0 {
            out.push(',');
        }
        if left as i32 - 1 == place {
            at = out.len();
        }
        out.push(d);
    }
    if !part.is_empty() {
        out.push('.');
        if place < 0 {
            at = out.len() + (-place - 1) as usize;
        }
        out.push_str(part);
    }
    (out, at)
}

/// Whether `c` may be typed after `text`.
pub fn accepts(text: &str, c: char, decimals: u8, negative: bool) -> bool {
    if text.len() >= 14 || text.ends_with(['k', 'm']) {
        return false;
    }
    match c {
        '0'..='9' => true,
        // A shorthand like 1.5m needs its point even on whole-number rows.
        '.' => !text.contains('.') && (decimals > 0 || !text.is_empty()),
        '-' => negative && text.is_empty(),
        'k' | 'm' => text.ends_with(|c: char| c.is_ascii_digit()),
        _ => false,
    }
}

/// The quick amounts under a money row: label and what it adds
/// (`None`: straight to the most the row allows).
pub fn chips(id: &str) -> &'static [(&'static str, Option<f64>)] {
    match id {
        "player.cash" => &[("+ $1,000", Some(1e3)), ("+ $5,000", Some(5e3)), ("Max $20,000", None)],
        "player.bank" => &[
            ("+ $10,000", Some(1e4)),
            ("+ $100,000", Some(1e5)),
            ("+ $1 million", Some(1e6)),
            ("+ $10 million", Some(1e7)),
        ],
        _ => &[],
    }
}

/// The one line money rows have room for beside their quick amounts.
pub fn hint(id: &str, pad: bool) -> Option<&'static str> {
    match id {
        "player.cash" if pad => Some("Set the exact total digit by digit. The game holds up to $20,000."),
        "player.bank" if pad => Some("Set the exact total digit by digit."),
        "player.cash" => Some("Type the exact total, then Enter. The game holds up to $20,000."),
        "player.bank" => Some("Type the exact total, then Enter. 250k and 1.5m work too."),
        _ => None,
    }
}

/// Money only goes up in this trainer; say so instead of nothing happening.
pub fn refusal(id: &str, now: f64, asked: f64) -> Option<String> {
    (matches!(id, "player.cash" | "player.bank") && asked < now).then(|| {
        format!(
            "You already have {}. This can only add money: spend some in the game to go lower.",
            show(now, 0, "$")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_and_show() {
        assert_eq!(show(1234567.0, 0, "$"), "$1,234,567");
        assert_eq!(show(999.0, 0, "$"), "$999");
        assert_eq!(show(-0.1, 1, ""), "-0.1");
        assert_eq!(show(-0.04, 1, ""), "0.0");
        assert_eq!(show(0.85, 2, "x"), "0.85x");
        assert_eq!(read("13,337"), Some(13337.0));
        assert_eq!(read("1.5m"), Some(1_500_000.0));
        assert_eq!(read("20k"), Some(20_000.0));
        for bad in ["", "-", "k", "1.2.3", "abc", "."] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }

    #[test]
    fn every_digit_has_its_place() {
        assert_eq!(places(0.0, 20_000.0, 0), (0, 4));
        assert_eq!(places(0.0, 1000.0, 0), (0, 3));
        assert_eq!(places(0.0, 2.0, 2), (-2, 0));
        let digit = |v, d, p| {
            let (s, at) = at_place(v, d, p);
            (s.clone(), s.as_bytes()[at] as char)
        };
        assert_eq!(digit(13_337.0, 0, 3), ("13,337".into(), '3'));
        assert_eq!(digit(13_337.0, 0, 4), ("13,337".into(), '1'));
        assert_eq!(digit(50.0, 0, 4), ("00,050".into(), '0'));
        assert_eq!(digit(0.85, 2, -1), ("0.85".into(), '8'));
        assert_eq!(digit(-1.25, 2, -2), ("-1.25".into(), '5'));
        assert_eq!(digit(999_999_999.0, 0, 8), ("999,999,999".into(), '9'));
    }

    #[test]
    fn typing_is_kept_sane() {
        assert!(accepts("", '7', 0, false));
        assert!(!accepts("", '-', 0, false));
        assert!(accepts("", '-', 0, true));
        assert!(!accepts("1.", '.', 2, false));
        assert!(!accepts("1k", '0', 0, false));
        assert!(!accepts("", 'k', 0, false));
        assert!(!accepts("12345678901234", '1', 0, false));
    }

    #[test]
    fn money_never_pretends_to_go_down() {
        assert!(refusal("player.cash", 500.0, 100.0).is_some());
        assert!(refusal("player.cash", 500.0, 501.0).is_none());
        assert!(refusal("time.hour", 5.0, 1.0).is_none());
    }
}
