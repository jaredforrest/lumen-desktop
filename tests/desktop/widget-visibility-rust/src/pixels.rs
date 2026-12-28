use super::*;
impl Image {
    pub(super) fn open(path: &Path) -> Result<Self> {
        let mut decoder = png::Decoder::new(File::open(path)?);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let mut bytes = vec![0; reader.output_buffer_size()];
        let frame = reader.next_frame(&mut bytes)?;
        let channels = match frame.color_type {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            other => return Err(fail(format!("Unsupported PNG type: {other:?}"))),
        };
        bytes.truncate(frame.buffer_size());
        Ok(Self {
            width: frame.width as usize,
            height: frame.height as usize,
            channels,
            bytes,
        })
    }
    pub(super) fn pixel(&self, x: f64, y: f64) -> Result<[u8; 3]> {
        let x = x.round() as isize;
        let y = y.round() as isize;
        require(
            x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height,
            format!(
                "Pixel outside screenshot: {x},{y} / {}x{}",
                self.width, self.height
            ),
        )?;
        let offset = (y as usize * self.width + x as usize) * self.channels;
        Ok([
            self.bytes[offset],
            self.bytes[offset + 1],
            self.bytes[offset + 2],
        ])
    }
    pub(super) fn variation(&self, rect: [f64; 4]) -> Result<f64> {
        let [x0, y0, x1, y1] = rect.map(|v| v.round() as isize);
        require(
            x0 >= 0
                && y0 >= 0
                && x1 > x0
                && y1 > y0
                && x1 as usize <= self.width
                && y1 as usize <= self.height,
            format!("Invalid clock crop: {rect:?}"),
        )?;
        let count = ((x1 - x0) * (y1 - y0)) as f64;
        let mut sums = [0.; 3];
        let mut squares = [0.; 3];
        for y in y0..y1 {
            for x in x0..x1 {
                let pixel = self.pixel(x as f64, y as f64)?;
                for channel in 0..3 {
                    let v = pixel[channel] as f64;
                    sums[channel] += v;
                    squares[channel] += v * v;
                }
            }
        }
        Ok((0..3)
            .map(|channel| {
                let mean = sums[channel] / count;
                (squares[channel] / count - mean * mean).max(0.).sqrt()
            })
            .fold(0., f64::max))
    }
}
pub(super) fn rows(state: &Value) -> Result<&[Value]> {
    state["rows"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| fail("Widget rows missing"))
}
pub(super) fn row<'a>(state: &'a Value, id: &str) -> Result<&'a Value> {
    rows(state)?
        .iter()
        .find(|row| row["id"] == id)
        .ok_or_else(|| fail(format!("Widget row {id} missing: {state}")))
}
pub(super) fn action_count(state: &Value) -> Result<usize> {
    Ok(state["actions"].as_array().ok_or("Actions missing")?.len())
}
pub(super) fn all_rows(state: &Value, predicate: impl Fn(&Value) -> bool) -> Result<bool> {
    Ok(rows(state)?.iter().all(predicate))
}
pub(super) fn contrast(style: &Value) -> Result<f64> {
    pub(super) fn luminance(value: &str) -> Result<f64> {
        require(
            value.len() >= 7 && value.starts_with('#'),
            format!("Invalid colour: {value}"),
        )?;
        let mut rgb = [0.; 3];
        for (channel, start) in [1, 3, 5].into_iter().enumerate() {
            let v = u8::from_str_radix(&value[start..start + 2], 16)? as f64 / 255.;
            rgb[channel] = if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            };
        }
        Ok(rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722)
    }
    let foreground = luminance(style["foreground"].as_str().ok_or("Foreground missing")?)?;
    let background = luminance(style["background"].as_str().ok_or("Background missing")?)?;
    let (light, dark) = if foreground > background {
        (foreground, background)
    } else {
        (background, foreground)
    };
    Ok((light + 0.05) / (dark + 0.05))
}
