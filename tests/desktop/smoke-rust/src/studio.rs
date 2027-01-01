use super::*;
impl Driver {
    pub(super) fn resolution(&self) -> Result<()> {
        if let Ok(scale) = env::var("LUMEN_RELEASE_SCALE") {
            let scale_number: f64 = scale.parse()?;
            require(
                [1.0, 1.25, 1.5].contains(&scale_number),
                "Unsupported review scale",
            )?;
            self.run_command(
                "swaymsg",
                &[&format!(
                    "output HEADLESS-1 resolution 2560x1440 scale {scale}"
                )],
            )?;
            let expected = (2560.0 / scale_number) as i64;
            self.wait_for("QHD review output geometry", || {
                Ok(self.ipc_json("status", &[])?["screens"]
                    .as_array()
                    .is_some_and(|rows| {
                        rows.iter().any(|r| {
                            r["name"] == "HEADLESS-1" && r["width"].as_i64() == Some(expected)
                        })
                    }))
            })?;
            save_json(
                &self.run.join("review-qhd.json"),
                &json!({"width":2560,"height":1440,"scale":scale_number}),
            )?;
        }
        Ok(())
    }
    pub(super) fn studio(&self) -> Result<()> {
        let studio = self.run.join("Documents/Review/Studio");
        fs::create_dir_all(&studio)?;
        self.studio_documents(&studio)?;
        self.studio_media(&studio)?;
        self.ipc("files", &[studio.to_str().ok_or("Studio path")?])?;
        self.wait_for("Studio content", || {
            Ok(self.state()?["busy"] == false && self.state()?["count"] == 14)
        })?;
        self.wait_for("Studio focus", || {
            Ok(self.ipc_json("status", &[])?["windows"]
                .as_array()
                .is_some_and(|rows| {
                    rows.iter().any(|r| {
                        r["title"].as_str().unwrap_or("").contains("Studio") && r["active"] == true
                    })
                }))
        })?;
        self.review_window("Files — Studio")?;
        Ok(())
    }

    fn studio_media(&self, studio: &Path) -> Result<()> {
        // Valid minimal media/archive files and a long name exercise varied list geometry.
        let mut wave = Vec::from(&b"RIFF"[..]);
        wave.extend(40u32.to_le_bytes());
        wave.extend(b"WAVEfmt ");
        wave.extend(16u32.to_le_bytes());
        wave.extend(1u16.to_le_bytes());
        wave.extend(1u16.to_le_bytes());
        wave.extend(8000u32.to_le_bytes());
        wave.extend(16000u32.to_le_bytes());
        wave.extend(2u16.to_le_bytes());
        wave.extend(16u16.to_le_bytes());
        wave.extend(b"data");
        wave.extend(4u32.to_le_bytes());
        wave.extend([0u8; 4]);
        fs::write(studio.join("Studio ambience.wav"), wave)?;
        fs::write(
            studio.join("Studio archive.zip"),
            [
                80u8, 75, 5, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
        )?;
        write(&studio.join(
                "Studio presentation with a deliberately long descriptive name for the upcoming release review.txt"),
            "Synthetic long-name sample.\n")?;
        Ok(())
    }
    fn studio_documents(&self, studio: &Path) -> Result<()> {
        for name in ["Projects", "Documents", "Images", "Notes"] {
            fs::create_dir_all(studio.join(name))?;
        }
        write(
            &studio.join("Release Notes.txt"),
            "Lumen Desktop\n\nA shared desktop experience.\n\nReview the shell, Files, Calendar and Settings.\n",
        )?;
        write(
            &studio.join("Project Plan.csv"),
            "Milestone,Status\nDesign review,In progress\nVisual baseline,Review\nRelease,Planned\n",
        )?;
        fs::copy(
            self.assets.join("wallpaper.png"),
            studio.join("Landscape.png"),
        )?;
        for (name, contents) in [
            ("README.md", "# Studio\n\nA synthetic review workspace.\n"),
            (
                "Project.json",
                r#"{"name":"Lumen Review","status":"in progress"}"#,
            ),
            (
                "Welcome.html",
                "<!doctype html><title>Studio</title><h1>Welcome to the studio</h1>",
            ),
            (
                "Poster.svg",
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"640\" height=\"480\"><rect width=\"640\" \
                    height=\"480\" fill=\"#336699\"/><text x=\"40\" y=\"240\" fill=\"white\" font-size=\"48\">\
                    Studio</text></svg>",
            ),
        ] {
            write(&studio.join(name), contents)?;
        }
        Ok(())
    }
}
