use super::*;
pub(super) fn find_window(node: &Value) -> Option<Value> {
    if node["name"] == "Icon catalogue" && node["visible"] == true {
        return Some(node.clone());
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(rows) = node[key].as_array() {
            for child in rows {
                if let Some(found) = find_window(child) {
                    return Some(found);
                }
            }
        }
    }
    None
}
pub(super) fn rgb(s: &str) -> Result<[i32; 3]> {
    let s = s.strip_prefix('#').ok_or("color")?;
    require(s.len() >= 6, "short color")?;
    Ok([0, 2, 4].map(|i| i32::from_str_radix(&s[i..i + 2], 16).unwrap_or(0)))
}
pub(super) struct Image {
    width: u32,
    height: u32,
    channels: usize,
    data: Vec<u8>,
}
impl Image {
    pub(super) fn load(path: &Path) -> Result<Self> {
        let mut decoder = png::Decoder::new(File::open(path)?);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let mut bytes = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut bytes)?;
        bytes.truncate(info.buffer_size());
        let channels = match info.color_type {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            _ => {
                return Err(error(format!(
                    "unsupported screenshot color {:?}",
                    info.color_type
                )));
            }
        };
        Ok(Self {
            width: info.width,
            height: info.height,
            channels,
            data: bytes,
        })
    }
    pub(super) fn pixel(&self, x: i32, y: i32) -> Result<[i32; 3]> {
        require(
            x >= 0 && y >= 0 && x < self.width as i32 && y < self.height as i32,
            format!("pixel out of bounds {x},{y}"),
        )?;
        let i = (y as usize * self.width as usize + x as usize) * self.channels;
        Ok([
            self.data[i] as i32,
            self.data[i + 1] as i32,
            self.data[i + 2] as i32,
        ])
    }
    pub(super) fn crop(&self, box_: [i32; 4]) -> Result<Vec<[i32; 3]>> {
        let [x0, y0, x1, y1] = box_;
        require(
            x0 >= 0
                && y0 >= 0
                && x1 <= self.width as i32
                && y1 <= self.height as i32
                && x0 < x1
                && y0 < y1,
            "invalid image crop",
        )?;
        let mut v = Vec::new();
        for y in y0..y1 {
            for x in x0..x1 {
                v.push(self.pixel(x, y)?);
            }
        }
        Ok(v)
    }
}
pub(super) fn painted(f: &Fixture, path: &Path, box_: Option<[i32; 4]>) -> Result<bool> {
    f.call("grim", &[path.to_str().ok_or("capture path")?])?;
    let im = Image::load(path)?;
    let pixels = im.crop(box_.unwrap_or([0, 0, im.width as i32, im.height as i32]))?;
    let n = pixels.len() as f64;
    let mut mean = [0.0; 3];
    let mut square = [0.0; 3];
    for p in pixels {
        for i in 0..3 {
            mean[i] += p[i] as f64;
            square[i] += (p[i] * p[i]) as f64;
        }
    }
    Ok(
        (0..3).any(|i| (square[i] / n - (mean[i] / n).powi(2)).max(0.0).sqrt() > 2.0)
            && (0..3).any(|i| mean[i] / n > 10.0),
    )
}
