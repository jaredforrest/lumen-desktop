use super::*;
impl Image {
    fn read(path: &Path) -> Result<Self> {
        let mut decoder = Decoder::new(BufReader::new(File::open(path)?));
        decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf)?;
        let raw = &buf[..info.buffer_size()];
        let channels = match info.color_type {
            ColorType::Rgb => 3,
            ColorType::Rgba => 4,
            ColorType::Grayscale => 1,
            ColorType::GrayscaleAlpha => 2,
            _ => return Err(fail("Unsupported PNG color")),
        };
        let mut pixels = Vec::with_capacity((info.width * info.height * 3) as usize);
        for pixel in raw.chunks_exact(channels) {
            match channels {
                1 | 2 => pixels.extend_from_slice(&[pixel[0], pixel[0], pixel[0]]),
                _ => pixels.extend_from_slice(&pixel[..3]),
            }
        }
        Ok(Self {
            width: info.width,
            height: info.height,
            pixels,
        })
    }
    pub(super) fn pixel(&self, x: i64, y: i64) -> [u8; 3] {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return [0; 3];
        }
        let n = (y as usize * self.width as usize + x as usize) * 3;
        [self.pixels[n], self.pixels[n + 1], self.pixels[n + 2]]
    }
    pub(super) fn crop(&self, x0: i64, y0: i64, x1: i64, y1: i64) -> Self {
        let w = (x1 - x0).max(0) as u32;
        let h = (y1 - y0).max(0) as u32;
        let mut pixels = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                pixels.extend_from_slice(&self.pixel(x0 + x as i64, y0 + y as i64));
            }
        }
        Self {
            width: w,
            height: h,
            pixels,
        }
    }
    pub(super) fn save(&self, path: &Path) -> Result<()> {
        let mut enc = Encoder::new(File::create(path)?, self.width, self.height);
        enc.set_color(ColorType::Rgb);
        enc.set_depth(BitDepth::Eight);
        enc.write_header()?.write_image_data(&self.pixels)?;
        Ok(())
    }
    pub(super) fn stats(&self) -> ([f64; 3], [f64; 3]) {
        let count = (self.width as usize * self.height as usize) as f64;
        if count == 0.0 {
            return ([0.0; 3], [0.0; 3]);
        }
        let mut sums = [0.0; 3];
        let mut squares = [0.0; 3];
        for pixel in self.pixels.chunks_exact(3) {
            for channel in 0..3 {
                let v = pixel[channel] as f64;
                sums[channel] += v;
                squares[channel] += v * v;
            }
        }
        let mut means = [0.0; 3];
        let mut deviation = [0.0; 3];
        for channel in 0..3 {
            means[channel] = sums[channel] / count;
            deviation[channel] = (squares[channel] / count - means[channel] * means[channel])
                .max(0.0)
                .sqrt();
        }
        (means, deviation)
    }
}
pub(super) fn number(value: &Value, key: &str) -> Result<i64> {
    value[key]
        .as_f64()
        .map(|v| v as i64)
        .ok_or_else(|| fail(format!("Missing {key} in {value}")))
}
pub(super) fn useful(mean: &[f64; 3], std: &[f64; 3]) -> bool {
    mean.iter().copied().fold(0.0, f64::max) > 10.0 && std.iter().copied().fold(0.0, f64::max) > 2.0
}
pub(super) fn screenshot(out: &Path, name: &str, env: &BTreeMap<String, String>) -> Result<Image> {
    let path = out.join(name);
    call("grim", &[&path_string(&path)], env)?;
    Image::read(&path)
}
