use super::*;
pub(super) struct Raster {
    w: i64,
    h: i64,
    pub(super) p: Vec<u8>,
}
impl Raster {
    pub(super) fn read(path: &Path) -> Result<Self> {
        let mut dec = Decoder::new(BufReader::new(File::open(path)?));
        dec.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
        let mut reader = dec.read_info()?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf)?;
        let c = match info.color_type {
            ColorType::Rgb => 3,
            ColorType::Rgba => 4,
            ColorType::Grayscale => 1,
            ColorType::GrayscaleAlpha => 2,
            _ => return Err(fail("Unsupported PNG color")),
        };
        let mut p = Vec::with_capacity((info.width * info.height * 3) as usize);
        for pixel in buf[..info.buffer_size()].chunks_exact(c) {
            if c <= 2 {
                p.extend_from_slice(&[pixel[0], pixel[0], pixel[0]])
            } else {
                p.extend_from_slice(&pixel[..3])
            }
        }
        Ok(Self {
            w: info.width as i64,
            h: info.height as i64,
            p,
        })
    }
    pub(super) fn pixel(&self, x: i64, y: i64) -> [u8; 3] {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return [0; 3];
        }
        let a = ((y * self.w + x) * 3) as usize;
        [self.p[a], self.p[a + 1], self.p[a + 2]]
    }
    pub(super) fn crop(&self, x0: i64, y0: i64, x1: i64, y1: i64) -> Self {
        let (w, h) = ((x1 - x0).max(0), (y1 - y0).max(0));
        let mut p = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                p.extend_from_slice(&self.pixel(x0 + x, y0 + y));
            }
        }
        Self { w, h, p }
    }
    pub(super) fn save(&self, path: &Path) -> Result<()> {
        let mut enc = Encoder::new(File::create(path)?, self.w as u32, self.h as u32);
        enc.set_color(ColorType::Rgb);
        enc.set_depth(BitDepth::Eight);
        enc.write_header()?.write_image_data(&self.p)?;
        Ok(())
    }
}
pub(super) fn color(v: &Value) -> Result<[u8; 3]> {
    Ok([
        round(n(v, "r")? * 255.0) as u8,
        round(n(v, "g")? * 255.0) as u8,
        round(n(v, "b")? * 255.0) as u8,
    ])
}
fn linear(c: u8) -> f64 {
    let v = c as f64 / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn luminance(c: [u8; 3]) -> f64 {
    linear(c[0]) * 0.2126 + linear(c[1]) * 0.7152 + linear(c[2]) * 0.0722
}
pub(super) fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
