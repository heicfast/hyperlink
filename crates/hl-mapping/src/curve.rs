//! Numeric kernels for stick/trigger shaping.
//!
//! The reference apps expose: effective-range (dead zone at the rim),
//! X/Y reverse, exchange, and a draggable sensitivity curve grid
//! (evidence: strings `rock_*`, `host_rock_help_content`,
//! `host_trigger_help_content`). These kernels are the desktop
//! equivalents, used by the editor preview and the output layer.

/// A point on a response curve; x and y both in 0.0..=1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    /// Input value.
    pub x: f32,
    /// Output value.
    pub y: f32,
}

/// Apply a radial dead zone: values inside `dz` collapse to the centre,
/// values outside are rescaled so the response starts where the zone
/// ends (no jump at the boundary — the standard anti-snap treatment).
///
/// `v` is the raw axis value in −1.0..=1.0; `dz` the dead-zone radius in
/// 0.0..1.0. Returns the shaped value in −1.0..=1.0.
#[must_use]
pub fn deadzone(v: f32, dz: f32) -> f32 {
    let dz = dz.clamp(0.0, 1.0);
    let v = v.clamp(-1.0, 1.0);
    let mag = v.abs();
    if mag <= dz || dz >= 1.0 {
        return 0.0;
    }
    let scaled = (mag - dz) / (1.0 - dz);
    scaled.copysign(v)
}

/// Piecewise-linear response curve through `points` (sorted by x on
/// entry; `x=0 → y=0` and `x=1 → y=1` are implied endpoints).
///
/// `v` in 0.0..=1.0 (magnitude domain — callers apply sign/reversal
/// separately). Returns the shaped magnitude in 0.0..=1.0.
#[must_use]
pub fn apply_curve(v: f32, points: &[CurvePoint]) -> f32 {
    let v = v.clamp(0.0, 1.0);
    let mut sorted: Vec<CurvePoint> = points.to_vec();
    sorted.push(CurvePoint { x: 0.0, y: 0.0 });
    sorted.push(CurvePoint { x: 1.0, y: 1.0 });
    sorted.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    // Clamp y of interior points to the unit range; the curve stays
    // inside the box even if a caller pushed a point beyond it.
    let segs: Vec<(f32, f32, f32, f32)> = sorted
        .windows(2)
        .filter_map(|w| {
            let (a, b) = (w.first()?, w.get(1)?);
            if b.x <= a.x {
                None
            } else {
                Some((a.x, a.y.clamp(0.0, 1.0), b.x, b.y.clamp(0.0, 1.0)))
            }
        })
        .collect();
    for (x0, y0, x1, y1) in segs {
        if v <= x1 {
            let t = (v - x0) / (x1 - x0);
            return (y0 + t * (y1 - y0)).clamp(0.0, 1.0);
        }
    }
    1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn deadzone_collapses_interior() {
        assert!(near(deadzone(0.0, 0.1), 0.0));
        assert!(near(deadzone(0.09, 0.1), 0.0));
        assert!(near(deadzone(-0.09, 0.1), 0.0));
    }

    #[test]
    fn deadzone_rescales_rim() {
        // With dz = 0.25, v = 1.0 must stay 1.0 (full rim).
        assert!(near(deadzone(1.0, 0.25), 1.0));
        assert!(near(deadzone(-1.0, 0.25), -1.0));
        // v exactly at the boundary maps to 0; halfway between boundary
        // and rim maps to half.
        assert!(near(deadzone(0.625, 0.25), 0.5));
    }

    #[test]
    fn deadzone_full_range_is_zero() {
        assert!(near(deadzone(0.7, 1.0), 0.0));
    }

    #[test]
    fn identity_curve_with_no_points() {
        assert!(near(apply_curve(0.25, &[]), 0.25));
        assert!(near(apply_curve(1.0, &[]), 1.0));
    }

    #[test]
    fn curve_monotone_points() {
        let pts = [CurvePoint { x: 0.5, y: 0.1 }];
        // Below the point: linear 0..(0.5,0.1).
        assert!(near(apply_curve(0.25, &pts), 0.05));
        // Above: (0.5,0.1)..(1,1).
        let t = (0.75 - 0.5) / (1.0 - 0.5);
        assert!(near(apply_curve(0.75, &pts), 0.1 + t * 0.9));
    }

    #[test]
    fn curve_clamps_out_of_range_points() {
        let pts = [CurvePoint { x: 0.5, y: 3.0 }];
        // y clamped to 1.0 inside the box.
        let out = apply_curve(0.5, &pts);
        assert!((0.0..=1.0).contains(&out));
    }
}
