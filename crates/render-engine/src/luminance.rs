use core_types::AdaptiveContrast;

#[must_use]
pub fn estimate_luma_from_rgba_sample(rgba: &[u8]) -> AdaptiveContrast {
    if rgba.len() < 4 {
        return AdaptiveContrast::from_luma(0.2);
    }
    let mut sum = 0.0_f32;
    let mut count = 0_usize;
    for px in rgba.as_chunks::<4>().0.iter().step_by(8) {
        let r = f32::from(px[0]) / 255.0;
        let g = f32::from(px[1]) / 255.0;
        let b = f32::from(px[2]) / 255.0;
        sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
        count += 1;
    }
    let avg = if count == 0 { 0.2 } else { sum / count as f32 };
    AdaptiveContrast::from_luma(avg)
}
