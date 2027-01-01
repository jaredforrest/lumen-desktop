use super::*;

impl Fixture {
    pub(super) fn screenshot(&self, name: &str, output: Option<&str>) -> Result<()> {
        let path = self.options.output.join(name);
        let path = path.to_str().ok_or("Screenshot path")?;
        if let Some(output) = output {
            self.call("grim", &["-o", output, path])?;
        } else {
            self.call("grim", &[path])?;
        }
        Ok(())
    }
    pub(super) fn pixel(&self, name: &str, x: usize, y: usize) -> Result<[u8; 3]> {
        let file = File::open(self.options.output.join(name))?;
        let mut decoder = png::Decoder::new(file);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let mut buffer = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buffer)?;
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
        require(
            x < info.width as usize && y < info.height as usize,
            "Pixel outside screenshot",
        )?;
        let index = (y * info.width as usize + x) * channels;
        Ok([buffer[index], buffer[index + 1], buffer[index + 2]])
    }
    pub(super) fn painted(&self, name: &str, [first, second]: [bool; 2]) -> Result<()> {
        wait_true(name, || {
            self.screenshot(name, None)?;
            let mut mismatches = Vec::new();
            for (x, shown) in [(300, first), (1100, second)] {
                let pixel = self.pixel(name, x, 10)?;
                let low = *pixel.iter().min().unwrap();
                let high = *pixel.iter().max().unwrap();
                let matches = if shown {
                    low > 20 && high < 120 && high - low < 25
                } else {
                    pixel[2] > pixel[0] + 40
                };
                if !matches {
                    mismatches.push(json!({"x":x,"shown":shown,"pixel":pixel}));
                }
            }
            save(
                &self.options.output.join(format!("{name}-pixels.json")),
                &json!(mismatches),
            )?;
            Ok(mismatches.is_empty())
        })
    }
    pub(super) fn desktop_painted(&self, name: &str, [first, second]: [bool; 2]) -> Result<()> {
        wait_true(name, || {
            self.screenshot(name, None)?;
            Ok([(300, first), (1100, second)]
                .into_iter()
                .all(|(x, shown)| {
                    self.pixel(name, x, 10).is_ok_and(|pixel| {
                        if shown {
                            *pixel.iter().min().unwrap() > 20
                        } else {
                            *pixel.iter().max().unwrap() < 10
                        }
                    })
                }))
        })
    }
}
