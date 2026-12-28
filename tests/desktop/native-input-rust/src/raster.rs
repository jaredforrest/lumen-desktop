use super::*;

pub struct Raster {
    pub width: i64,
    pub height: i64,
    pub pixels: Vec<u8>,
}
impl Raster {
    pub fn read(path: &Path) -> Result<Self> {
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
            _ => return Err(fail("Unsupported PNG color type")),
        };
        let mut pixels = Vec::with_capacity((info.width * info.height * 3) as usize);
        for pixel in data[..info.buffer_size()].chunks_exact(channels) {
            if channels <= 2 {
                pixels.extend_from_slice(&[pixel[0], pixel[0], pixel[0]])
            } else {
                pixels.extend_from_slice(&pixel[..3])
            }
        }
        Ok(Self {
            width: info.width as i64,
            height: info.height as i64,
            pixels,
        })
    }
    pub fn pixel(&self, x: i64, y: i64) -> [u8; 3] {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return [0; 3];
        }
        let at = ((y * self.width + x) * 3) as usize;
        [self.pixels[at], self.pixels[at + 1], self.pixels[at + 2]]
    }
    pub fn crop(&self, x0: i64, y0: i64, x1: i64, y1: i64) -> Self {
        let width = (x1 - x0).max(0);
        let height = (y1 - y0).max(0);
        let mut pixels = Vec::with_capacity((width * height * 3) as usize);
        for y in 0..height {
            for x in 0..width {
                pixels.extend_from_slice(&self.pixel(x0 + x, y0 + y));
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let mut encoder = Encoder::new(File::create(path)?, self.width as u32, self.height as u32);
        encoder.set_color(ColorType::Rgb);
        encoder.set_depth(BitDepth::Eight);
        encoder.write_header()?.write_image_data(&self.pixels)?;
        Ok(())
    }
    pub fn deviation(&self) -> [f64; 3] {
        let count = (self.width * self.height) as f64;
        if count == 0.0 {
            return [0.0; 3];
        }
        let (mut sum, mut sq) = ([0.0; 3], [0.0; 3]);
        for p in self.pixels.chunks_exact(3) {
            for c in 0..3 {
                let v = p[c] as f64;
                sum[c] += v;
                sq[c] += v * v
            }
        }
        let mut out = [0.0; 3];
        for c in 0..3 {
            out[c] = (sq[c] / count - (sum[c] / count).powi(2)).max(0.0).sqrt()
        }
        out
    }
    pub fn each(&self) -> impl Iterator<Item = [u8; 3]> + '_ {
        self.pixels.chunks_exact(3).map(|p| [p[0], p[1], p[2]])
    }
}
