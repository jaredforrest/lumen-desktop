use super::*;
impl RgbImage {
    pub(super) fn open(path: &Path) -> Result<Self> {
        let mut decoder = png::Decoder::new(File::open(path)?);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let mut buffer = vec![0; reader.output_buffer_size()];
        let frame = reader.next_frame(&mut buffer)?;
        let channels = match frame.color_type {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            other => return Err(fail(format!("Unsupported screenshot colour: {other:?}"))),
        };
        let bytes = buffer[..frame.buffer_size()]
            .chunks_exact(channels)
            .flat_map(|pixel| pixel[..3].to_vec())
            .collect();
        Ok(Self {
            width: frame.width as usize,
            height: frame.height as usize,
            bytes,
        })
    }
    pub(super) fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        let start = (y * self.width + x) * 3;
        [
            self.bytes[start],
            self.bytes[start + 1],
            self.bytes[start + 2],
        ]
    }
    pub(super) fn moments(&self, rect: [usize; 4]) -> Result<([f64; 3], [f64; 3])> {
        require(
            rect[0] < rect[2]
                && rect[1] < rect[3]
                && rect[2] <= self.width
                && rect[3] <= self.height,
            "Invalid screenshot crop",
        )?;
        let count = ((rect[2] - rect[0]) * (rect[3] - rect[1])) as f64;
        let mut sums = [0.; 3];
        let mut squares = [0.; 3];
        for y in rect[1]..rect[3] {
            for x in rect[0]..rect[2] {
                let pixel = self.pixel(x, y);
                for channel in 0..3 {
                    let value = pixel[channel] as f64;
                    sums[channel] += value;
                    squares[channel] += value * value;
                }
            }
        }
        let mut means = [0.; 3];
        let mut deviations = [0.; 3];
        for channel in 0..3 {
            means[channel] = sums[channel] / count;
            deviations[channel] = (squares[channel] / count - means[channel] * means[channel])
                .max(0.)
                .sqrt();
        }
        Ok((means, deviations))
    }
    pub(super) fn equal_crop(&self, other: &Self, rect: [usize; 4]) -> Result<bool> {
        require(
            self.width == other.width
                && self.height == other.height
                && rect[2] <= self.width
                && rect[3] <= self.height,
            "Incompatible screenshot crops",
        )?;
        for y in rect[1]..rect[3] {
            for x in rect[0]..rect[2] {
                if self.pixel(x, y) != other.pixel(x, y) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}
