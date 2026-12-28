use super::*;
impl Capture {
    pub(super) fn read(path: &Path) -> Result<Self> {
        let mut decoder = png::Decoder::new(File::open(path)?);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let mut data = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut data)?;
        let channels = match info.color_type {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            _ => {
                return Err(fail(format!(
                    "Unsupported PNG color: {:?}",
                    info.color_type
                )));
            }
        };
        data.truncate(info.buffer_size());
        Ok(Self {
            width: info.width as usize,
            height: info.height as usize,
            channels,
            data,
        })
    }
    pub(super) fn pixel(&self, x: i64, y: i64) -> Result<[u8; 3]> {
        require(
            x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height,
            "Pixel outside capture",
        )?;
        let index = (y as usize * self.width + x as usize) * self.channels;
        Ok([self.data[index], self.data[index + 1], self.data[index + 2]])
    }
}
pub(super) fn vivid(pixel: [u8; 3]) -> bool {
    [[255, 0, 255], [0, 255, 0], [0, 255, 255]]
        .into_iter()
        .any(|color| {
            pixel
                .iter()
                .zip(color)
                .all(|(actual, expected)| (*actual as i16 - expected as i16).abs() <= 3)
        })
}
pub(super) fn pixel_match(actual: [u8; 3], expected: [u8; 3]) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(a, b)| (*a as i16 - b as i16).abs() <= 3)
}
pub(super) fn coordinates(
    left: i64,
    right: i64,
    top: i64,
    bottom_pixel: i64,
    band: i64,
) -> HashSet<(i64, i64)> {
    let mut coordinates = HashSet::<(i64, i64)>::new();
    for py in (top - 4)..(top + band) {
        for px in (left - 4)..(right + 4) {
            coordinates.insert((px, py));
        }
    }
    for py in (bottom_pixel - band)..(bottom_pixel + 4) {
        for px in (left - 4)..(right + 4) {
            coordinates.insert((px, py));
        }
    }
    for px in (left - 4)..(left + band) {
        for py in (top - 4)..(bottom_pixel + 4) {
            coordinates.insert((px, py));
        }
    }
    for px in (right - band)..(right + 4) {
        for py in (top - 4)..(bottom_pixel + 4) {
            coordinates.insert((px, py));
        }
    }
    coordinates
}
