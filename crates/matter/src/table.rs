//! Reading measured tables: straight lines between points, and jumps where a phase changes.

/// Value at `x`, continued with the last slope outside the table.
pub fn along(t: &[[f64; 2]], x: f64) -> f64 {
    let i = t.partition_point(|r| r[0] <= x).clamp(1, t.len() - 1);
    // Never measure a slope across a jump.
    let i = if t[i][0] == t[i - 1][0] { if x < t[i][0] { i - 1 } else { i + 1 } } else { i }
        .clamp(1, t.len() - 1);
    let ([a, u], [b, v]) = (t[i - 1], t[i]);
    u + (v - u) * (x - a) / (b - a)
}
/// Value at `x`, held at the ends.
pub fn hold(t: &[[f64; 2]], x: f64) -> f64 {
    along(t, x.clamp(t[0][0], t[t.len() - 1][0]))
}
/// Where the values reach `y`, and the share of the jump that is done if that is inside one.
pub fn back(t: &[[f64; 2]], y: f64) -> (f64, f64) {
    let i = t.partition_point(|r| r[1] <= y).clamp(1, t.len() - 1);
    let ([a, u], [b, v]) = (t[i - 1], t[i]);
    if a == b { (a, ((y - u) / (v - u)).clamp(0.0, 1.0)) } else { (a + (b - a) * (y - u) / (v - u), 0.0) }
}
pub fn slope(t: &[[f64; 2]], x: f64) -> f64 {
    let d = 1e-3;
    let up = along(t, x + d) - along(t, x);
    let down = along(t, x) - along(t, x - d);
    // The smaller one leaves out a latent heat.
    up.min(down) / d
}
/// Straight lines on two logarithmic scales, held at the ends.
pub fn log_log(t: &[[f64; 2]], x: f64) -> f64 {
    if t.is_empty() {
        return 0.0;
    }
    let x = x.clamp(t[0][0], t[t.len() - 1][0]);
    let i = t.partition_point(|r| r[0] <= x).clamp(1, t.len() - 1);
    let ([a, u], [b, v]) = (t[i - 1], t[i]);
    (u.ln() + (v / u).ln() * (x / a).ln() / (b / a).ln()).exp()
}
