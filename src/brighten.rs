//! Lifting dark screenshots so their thumbnails can be made out.

/// The average brightness, from 0 to 1, that darker pictures are lifted towards.
const TARGET: f32 = 0.25;
/// The strongest lift: lower values would wash a picture out and show its noise.
const STRONGEST: f32 = 0.5;

/// Brightens RGBA pixels if they are dark on average. It is a gamma curve, so black stays black,
/// white stays white, and only the shades between move.
pub fn brighten(pixels: &mut [u8]) {
    let luma =
        |p: &[u8]| 0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]);
    let count = pixels.len() / 4;
    let mean = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| luma(p))
        .sum::<f32>()
        / (count.max(1) as f32 * 255.0);
    if mean <= 0.0 || mean >= TARGET {
        return;
    }
    let gamma = (TARGET.ln() / mean.ln()).max(STRONGEST);
    let curve: [u8; 256] =
        std::array::from_fn(|i| ((i as f32 / 255.0).powf(gamma) * 255.0).round() as u8);
    for pixel in pixels.as_chunks_mut::<4>().0 {
        for channel in &mut pixel[..3] {
            *channel = curve[usize::from(*channel)];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifts_a_dark_picture_and_keeps_black_and_alpha() {
        let mut pixels = [0, 0, 0, 255, 40, 40, 40, 255];
        brighten(&mut pixels);
        assert_eq!(&pixels[..4], &[0, 0, 0, 255]);
        assert!(pixels[4] > 40);
        assert_eq!(pixels[7], 255);
    }

    #[test]
    fn leaves_bright_and_black_pictures_alone() {
        for shade in [0, 128, 255] {
            let mut pixels = [shade, shade, shade, 255];
            brighten(&mut pixels);
            assert_eq!(pixels[0], shade);
        }
    }
}
