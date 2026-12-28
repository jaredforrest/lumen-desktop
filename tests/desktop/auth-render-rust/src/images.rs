use super::*;

fn rgb(path: &Path) -> Result<(usize, usize, Vec<[u8; 3]>)> {
    let mut decoder = png::Decoder::new(File::open(path)?);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut bytes = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut bytes)?;
    let pixels = bytes[..info.buffer_size()]
        .chunks(match info.color_type {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            _ => return Err(fail("Unexpected PNG color type")),
        })
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    Ok((info.width as usize, info.height as usize, pixels))
}
pub(super) fn same_layout(first: &Path, second: &Path) -> Result<usize> {
    let (width, height, a) = rgb(first)?;
    let (other_width, other_height, b) = rgb(second)?;
    require(
        width == other_width && height == other_height,
        "Login and lock preview sizes differ",
    )?;
    Ok(a.iter()
        .zip(b)
        .filter(|(a, b)| (0..3).any(|index| a[index].abs_diff(b[index]) > 8))
        .count())
}

pub(super) fn unique_pixels(path: &Path) -> Result<usize> {
    let (_, _, pixels) = rgb(path)?;
    Ok(pixels
        .into_iter()
        .collect::<std::collections::HashSet<_>>()
        .len())
}
