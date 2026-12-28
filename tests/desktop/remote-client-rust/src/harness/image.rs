use super::*;
impl Harness {
    pub fn safe_target(&self) -> Result<Value> {
        let state = self.target()?;
        ensure(
            !state["text"]
                .as_str()
                .unwrap_or("")
                .contains(&self.password),
            "Credential routing failed; no target receipt retained",
        )?;
        Ok(state)
    }
    pub fn capture(&self, name: &str) -> Result<()> {
        self.call(
            "grim",
            &[
                "-o",
                "HEADLESS-1",
                self.out.join(name).to_str().ok_or("Capture path")?,
            ],
        )?;
        Ok(())
    }
    pub fn pixels(&self, name: &str) -> Result<Value> {
        let file = File::open(self.out.join(name))?;
        let mut decoder = png::Decoder::new(file);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let mut bytes = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut bytes)?;
        let stride = if info.color_type == png::ColorType::Rgba {
            4
        } else {
            3
        };
        let mut counts = [0_u64; 4];
        for pixel in bytes[..info.buffer_size()].chunks_exact(stride) {
            for (index, color) in [
                [0xd0, 0x40, 0x40],
                [0x40, 0xc0, 0x80],
                [0x40, 0x70, 0xd0],
                [0xe0, 0xb0, 0x40],
            ]
            .iter()
            .enumerate()
            {
                if pixel[..3] == color[..] {
                    counts[index] += 1;
                }
            }
        }
        ensure(
            counts.iter().all(|count| *count > 30000),
            format!("Actual remote framebuffer palette absent: {counts:?}"),
        )?;
        Ok(json!({"#d04040":counts[0],"#40c080":counts[1],"#4070d0":counts[2],"#e0b040":counts[3]}))
    }
    pub fn log(&self, name: &str) -> String {
        fs::read_to_string(self.out.join(name)).unwrap_or_default()
    }
}
