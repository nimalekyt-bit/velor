use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MagnifiedSlot {
    pub scale: f32,
    pub offset_along_axis: f32,
    pub lift: f32,
}

#[must_use]
pub fn compute_magnification(
    item_count: usize,
    base_size: f32,
    spacing: f32,
    cursor_along_axis: Option<f32>,
    max_scale: f32,
    influence_radius: f32,
) -> Vec<MagnifiedSlot> {
    if item_count == 0 {
        return Vec::new();
    }

    let step = base_size + spacing;
    let total_base =
        item_count as f32 * base_size + (item_count.saturating_sub(1) as f32) * spacing;
    let start = -total_base * 0.5 + base_size * 0.5;

    let mut scales = Vec::with_capacity(item_count);
    for idx in 0..item_count {
        let center = start + idx as f32 * step;
        let scale = match cursor_along_axis {
            Some(c) if max_scale > 1.0 && influence_radius > 1.0 => {
                let dist = (c - center).abs();
                if dist < influence_radius {
                    let t = 0.5 * (1.0 + (PI * dist / influence_radius).cos());
                    1.0 + (max_scale - 1.0) * t
                } else {
                    1.0
                }
            }
            _ => 1.0,
        };
        scales.push(scale);
    }

    let mut total_scaled = 0.0_f32;
    for (idx, s) in scales.iter().enumerate() {
        total_scaled += base_size * s;
        if idx + 1 < item_count {
            total_scaled += spacing;
        }
    }

    let mut cursor = -total_scaled * 0.5;
    let mut result = Vec::with_capacity(item_count);
    for s in scales {
        let w = base_size * s;
        let center = cursor + w * 0.5;
        let lift = (s - 1.0) * base_size * 0.35;
        result.push(MagnifiedSlot {
            scale: s,
            offset_along_axis: center,
            lift,
        });
        cursor += w + spacing;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centered_cursor_enlarges_nearest_item() {
        let slots = compute_magnification(5, 48.0, 8.0, Some(0.0), 1.5, 140.0);
        assert_eq!(slots.len(), 5);
        assert!(slots[2].scale > slots[0].scale);
        assert!((slots[2].scale - 1.5).abs() < 0.01);
    }
}
