//! Numbers written for people. Digits stop where the resolution does.

/// A length with at most `digits` significant figures and no padding zeros.
pub fn length(si: f64, digits: usize) -> String {
    let a = si.abs();
    let (scale, unit) = match a {
        0.0 => (1e-9, "nm"),
        _ if a < 0.9995e-9 => (1e-12, "pm"),
        _ if a < 9.995e-6 => (1e-9, "nm"),
        _ if a < 0.9995e-3 => (1e-6, "\u{b5}m"),
        _ if a < 0.9995 => (1e-3, "mm"),
        _ => (1.0, "m"),
    };
    format!("{} {unit}", number(si / scale, digits))
}

/// A length in one named unit, with decimals down to `step` metres and no further.
pub fn length_to(si: f64, scale: f64, unit: &str, step: f64) -> String {
    let dec = (-(step / scale).log10()).ceil().clamp(0.0, 9.0) as usize;
    format!("{} {unit}", group(&format!("{:.dec$}", si / scale)))
}

/// At most `digits` significant figures, thousands separated.
pub fn number(v: f64, digits: usize) -> String {
    if v == 0.0 || !v.is_finite() {
        return if v == 0.0 { "0".into() } else { "unknown".into() };
    }
    let drop = v.abs().log10().floor() as i32 + 1 - digits as i32;
    let s = if drop > 0 {
        let ten = 10f64.powi(drop);
        format!("{:.0}", (v / ten).round() * ten)
    } else {
        format!("{v:.*}", -drop as usize)
    };
    group(if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s })
}

fn group(s: &str) -> String {
    let (sign, s) = s.strip_prefix('-').map_or(("", s), |r| ("\u{2212}", r));
    let (int, frac) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
    let mut out = String::from(sign);
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if let Some(f) = frac {
        out.push('.');
        out.push_str(f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_are_never_invented() {
        assert_eq!(number(1100.0, 5), "1,100");
        assert_eq!(number(0.147_928_99, 4), "0.1479");
        assert_eq!(number(-12_345.678, 3), "\u{2212}12,300");
        assert_eq!(number(9.996, 3), "10");
        assert_eq!(number(f64::NAN, 3), "unknown");
        assert_eq!(length(137.5e-9, 4), "137.5 nm");
        assert_eq!(length(0.012, 3), "12 mm");
        assert_eq!(length(0.182e-9, 3), "182 pm");
        assert_eq!(length_to(1.048_808_8e-3, 1e-3, "mm", 1e-5), "1.05 mm");
        assert_eq!(length_to(1.048_808_8e-3, 1e-3, "mm", 1e-9), "1.048809 mm");
        assert_eq!(length_to(1100e-9, 1e-9, "nm", 1e-9), "1,100 nm");
    }
}
