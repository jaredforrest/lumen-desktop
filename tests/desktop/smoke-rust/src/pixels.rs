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
        let [left, top, right, bottom] = rect;
        let count = ((right - left) * (bottom - top)) as f64;
        let mut channels = [Channel::default(); 3];
        for y in top..bottom {
            let row = y * self.width;
            let crop = &self.bytes[(row + left) * 3..(row + right) * 3];
            for rgb in crop.chunks_exact(3) {
                for (channel, sample) in channels.iter_mut().zip(rgb) {
                    channel.record(*sample);
                }
            }
        }
        let means = channels.map(|channel| channel.sum / count);
        let deviations = std::array::from_fn(|i| channels[i].deviation(means[i], count));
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

#[derive(Default, Clone, Copy)]
struct Channel {
    sum: f64,
    squares: f64,
}

impl Channel {
    fn record(&mut self, sample: u8) {
        let value = f64::from(sample);
        self.sum += value;
        self.squares += value * value;
    }
    fn deviation(&self, mean: f64, count: f64) -> f64 {
        (self.squares / count - mean * mean).max(0.).sqrt()
    }
}

#[test]
fn moments_respect_crop_stride_and_channel_order() -> Result<()> {
    let image = RgbImage {
        width: 3,
        height: 2,
        bytes: vec![
            255, 255, 255, 1, 10, 30, 1, 18, 30, 0, 0, 0, 5, 10, 30, 5, 18, 30,
        ],
    };
    let (mean, deviation) = image.moments([1, 0, 3, 2])?;
    assert_eq!(mean, [3., 14., 30.]);
    assert_eq!(deviation, [2., 4., 0.]);
    for invalid in [[1, 0, 1, 2], [1, 1, 3, 0], [1, 0, 4, 2], [0, 0, 2, 3]] {
        assert!(image.moments(invalid).is_err());
    }
    Ok(())
}
