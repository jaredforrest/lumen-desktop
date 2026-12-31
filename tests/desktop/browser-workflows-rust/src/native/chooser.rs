use super::*;

impl Native {
    pub(super) fn open_save(&mut self) -> Result<Value> {
        if self.keyboard_route_active {
            ensure(
                self.current_main()?["focused"] == true
                    && self.evaluate("document.hasFocus()")? == true,
                "Keyboard-only save requires the captured browser/page to retain focus",
            )?;
        } else {
            self.click_page("#sample")?;
        }
        let existing = self
            .windows()?
            .into_iter()
            .map(|node| node["id"].clone())
            .collect::<HashSet<_>>();
        self.key(&["-M", "ctrl", "-k", "s", "-m", "ctrl"])?;
        let chooser = self.wait_window(
            |node| !existing.contains(&node["id"]),
            "real Save As chooser",
        )?;
        ensure(
            chooser["lumen_relationships"]["parent"] == self.main["id"],
            "Save chooser parent wrong",
        )?;
        ensure(
            chooser["border"] == "csd" && chooser["deco_rect"]["height"] == 0,
            "Save chooser must use client decoration",
        )?;
        self.chooser_mapped
            .insert(as_i64(&chooser, "id")?, Instant::now());
        Ok(chooser)
    }
    pub(super) fn choose_path(
        &mut self,
        path: &Path,
        chooser: &Value,
        finish_entry: bool,
    ) -> Result<()> {
        if self.keyboard_route_active {
            return self.choose_path_keyboard(path, chooser);
        }
        let id = as_i64(chooser, "id")?;
        self.chooser_mapped.entry(id).or_insert_with(Instant::now);
        ensure(
            path.parent() == Some(self.downloads.as_path()),
            "Unexpected chooser target directory",
        )?;
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&[&path.file_name().ok_or("target name")?.to_string_lossy()])?;
        if finish_entry {
            self.key(&["-k", "Tab"])?;
        }
        let mapped = self.chooser_mapped[&id];
        wait(
            "provider minimum chooser display duration",
            Duration::from_secs(3),
            || Ok((mapped.elapsed() >= Duration::from_millis(500)).then_some(())),
        )?;
        self.capture("chooser-accept.png")?;
        self.accept_path(chooser)
    }
    pub(super) fn accept_path(&mut self, chooser: &Value) -> Result<()> {
        if self.opt.gtk_theme_directory.is_some() {
            ensure(
                self.windows()?
                    .iter()
                    .any(|row| row["id"] == chooser["id"] && row["focused"] == true),
                "Themed chooser lost keyboard focus",
            )?;
            save(
                &self.out.join("chooser-accept-bounds.json"),
                &json!({"native":chooser,"route":"physical Alt+S in captured English themed chooser; pointer target \
                    appearance is not inferred"}),
            )?;
            return self.key(&["-M", "alt", "-k", "s", "-m", "alt"]);
        }
        let image = Image::load_png(&self.out.join("chooser-accept.png"))?;
        let components = self.chooser_buttons(&image, &chooser["rect"])?;
        ensure(
            components.len() == 2,
            format!("Chooser painted buttons: {components:?}"),
        )?;
        let target = *components
            .iter()
            .max_by_key(|bounds| bounds[0])
            .ok_or("chooser button")?;
        save(
            &self.out.join("chooser-accept-bounds.json"),
            &json!({"native":chooser,"buttons":components,"target":target}),
        )?;
        self.pointer_click(
            ((target[0] + target[2]) / 2) as f64,
            ((target[1] + target[3]) / 2) as f64,
        )?;
        self.call(&[
            "grim".into(),
            "-c".into(),
            self.out
                .join("chooser-click-cursor.png")
                .display()
                .to_string(),
        ])?;
        Ok(())
    }
    pub(super) fn chooser_buttons(&self, image: &Image, rect: &Value) -> Result<Vec<[usize; 4]>> {
        let x0 = as_i64(rect, "x")?.max(0) as usize;
        let y0 = as_i64(rect, "y")?.max(0) as usize;
        let x1 = (x0 + as_i64(rect, "width")? as usize).min(image.width);
        let y1 = (y0 + 100).min(image.height);
        let mut seen = HashSet::new();
        let mut components = Vec::new();
        for y in y0..y1 {
            for x in x0..x1 {
                if seen.contains(&(x, y))
                    || !chooser_pixel(image.pixel(x, y), self.portal_facts.is_some())
                {
                    continue;
                }
                let [left, top, right, bottom] =
                    self.button_region(image, &mut seen, (x, y), [x0, y0, x1, y1]);
                if (50..=150).contains(&(right - left))
                    && (20..=60).contains(&(bottom - top))
                    && top - y0 < 20
                {
                    components.push([left, top, right, bottom]);
                }
            }
        }
        Ok(components)
    }
    pub(super) fn button_region(
        &self,
        image: &Image,
        seen: &mut HashSet<(usize, usize)>,
        (x, y): (usize, usize),
        [x0, y0, x1, y1]: [usize; 4],
    ) -> [usize; 4] {
        let mut queue = VecDeque::from([(x, y)]);
        seen.insert((x, y));
        let (mut left, mut right, mut top, mut bottom) = (x, x, y, y);
        while let Some((px, py)) = queue.pop_front() {
            left = left.min(px);
            right = right.max(px);
            top = top.min(py);
            bottom = bottom.max(py);
            for (nx, ny) in [
                (px.wrapping_sub(1), py),
                (px + 1, py),
                (px, py.wrapping_sub(1)),
                (px, py + 1),
            ] {
                if nx >= x0
                    && nx < x1
                    && ny >= y0
                    && ny < y1
                    && !seen.contains(&(nx, ny))
                    && chooser_pixel(image.pixel(nx, ny), self.portal_facts.is_some())
                {
                    seen.insert((nx, ny));
                    queue.push_back((nx, ny));
                }
            }
        }
        [left, top, right, bottom]
    }
}
