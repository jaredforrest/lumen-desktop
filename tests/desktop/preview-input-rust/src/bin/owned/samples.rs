use super::*;

pub(super) fn resource_pid(path: &Path) -> Result<(u32, String)> {
    let folder = path
        .parent()
        .ok_or("resource parent")?
        .file_name()
        .ok_or("resource folder")?
        .to_string_lossy();
    let mut parts = folder.split('-');
    Ok((
        parts.next().ok_or("PID")?.parse()?,
        parts.next().ok_or("start token")?.to_owned(),
    ))
}
pub(super) fn pdf(path: &Path) -> Result<Vec<u8>> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R] /Count 3 >>".to_vec(),
    ];
    for (index, color) in ["1 0 0", "0 1 0", "0 0 1"].iter().enumerate() {
        let drawing = format!("{color} rg 0 0 320 240 re f");
        objects.push(
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 240] /Contents {} 0 R /Resources << >> >>",
                4+index*2).into_bytes());
        objects.push(
            format!(
                "<< /Length {} >>\nstream\n{drawing}\nendstream",
                drawing.len()
            )
            .into_bytes(),
        )
    }
    let mut content = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(content.len());
        content.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        content.extend_from_slice(object);
        content.extend_from_slice(b"\nendobj\n")
    }
    let xref = content.len();
    content.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        content.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes())
    }
    content.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    fs::write(path, &content)?;
    Ok(content)
}
pub(super) fn bmp(path: &Path, rgb: [u8; 3]) -> Result<()> {
    let width = 4096u32;
    let height = 2560u32;
    let bytes = width * height * 3;
    let mut header = [0u8; 54];
    header[0..2].copy_from_slice(b"BM");
    header[2..6].copy_from_slice(&(54 + bytes).to_le_bytes());
    header[10..14].copy_from_slice(&54u32.to_le_bytes());
    header[14..18].copy_from_slice(&40u32.to_le_bytes());
    header[18..22].copy_from_slice(&width.to_le_bytes());
    header[22..26].copy_from_slice(&height.to_le_bytes());
    header[26..28].copy_from_slice(&1u16.to_le_bytes());
    header[28..30].copy_from_slice(&24u16.to_le_bytes());
    header[34..38].copy_from_slice(&bytes.to_le_bytes());
    let mut file = BufWriter::new(fs::File::create(path)?);
    file.write_all(&header)?;
    let row = [rgb[2], rgb[1], rgb[0]].repeat(width as usize);
    for _ in 0..height {
        file.write_all(&row)?
    }
    file.flush()?;
    Ok(())
}
pub(super) fn bmp_pixel(path: &Path) -> Result<[u8; 3]> {
    let data = fs::read(path)?;
    ensure(
        data.starts_with(b"BM") && data.len() > 57,
        "Snapshot is not BMP",
    )?;
    Ok([data[56], data[55], data[54]])
}
