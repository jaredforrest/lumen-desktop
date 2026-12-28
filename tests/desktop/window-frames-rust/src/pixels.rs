use super::*;

pub(super) struct RgbImage {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}
impl RgbImage {
    pub(super) fn read(path: &Path) -> Result<Self> {
        let mut decoder = Decoder::new(BufReader::new(File::open(path)?));
        decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let mut data = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut data)?;
        let channels = match info.color_type {
            ColorType::Rgb => 3,
            ColorType::Rgba => 4,
            ColorType::Grayscale => 1,
            ColorType::GrayscaleAlpha => 2,
            _ => return Err(fail("Unsupported PNG format")),
        };
        let mut pixels = Vec::new();
        for part in data[..info.buffer_size()].chunks_exact(channels) {
            if channels <= 2 {
                pixels.extend_from_slice(&[part[0], part[0], part[0]])
            } else {
                pixels.extend_from_slice(&part[..3])
            }
        }
        Ok(Self {
            width: info.width as usize,
            height: info.height as usize,
            pixels,
        })
    }
    pub(super) fn pixel(&self, x: i64, y: i64) -> [u8; 3] {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return [0; 3];
        }
        let p = (y as usize * self.width + x as usize) * 3;
        [self.pixels[p], self.pixels[p + 1], self.pixels[p + 2]]
    }
}
