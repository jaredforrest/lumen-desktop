use super::*;
#[path = "../../fixture-support/controls/moments.rs"]
mod moments;
pub(super) fn screenshot_moments(path: &Path, rect: [usize; 4]) -> Result<([f64; 3], [f64; 3])> {
    moments::measure(path, rect, "Invalid wallpaper capture crop")
}
pub(super) fn solid_png(path: &Path, width: u32, height: u32, color: [u8; 3]) -> Result<()> {
    let mut encoder = png::Encoder::new(File::create(path)?, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 3);
    for _ in 0..width * height {
        pixels.extend_from_slice(&color);
    }
    writer.write_image_data(&pixels)?;
    Ok(())
}
pub(super) fn whole_image_mean(path: &Path) -> Result<[f64; 3]> {
    let decoder = png::Decoder::new(File::open(path)?);
    let info = decoder.read_info()?;
    let width = info.info().width as usize;
    let height = info.info().height as usize;
    Ok(screenshot_moments(path, [0, 0, width, height])?.0)
}
