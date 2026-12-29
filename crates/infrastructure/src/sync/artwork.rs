use super::*;
use image::{
    imageops::FilterType,
    DynamicImage,
    ImageFormat::{self, Png, WebP},
    ImageReader, Limits,
};
use std::io::Cursor;
const BAD: Error = Invalid("图片格式或尺寸不符合要求");
pub(super) const LIMIT: u64 = 2 * 1024 * 1024;
fn decode(raw: &[u8], format: ImageFormat, max: u32) -> Result<DynamicImage> {
    if format == Png {
        if !raw.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") {
            return Err(BAD);
        }
        let mut rest = &raw[8..];
        loop {
            if rest.len() < 12 {
                return Err(BAD);
            }
            let n = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
            if n > rest.len() - 12
                || &rest[4..8] == b"acTL"
                || crc32fast::hash(&rest[4..8 + n]).to_be_bytes() != rest[8 + n..12 + n]
            {
                return Err(BAD);
            }
            if &rest[4..8] == b"IEND" {
                if n != 0 || rest.len() != 12 {
                    return Err(BAD);
                }
                break;
            }
            rest = &rest[12 + n..];
        }
    } else if raw.get(12..16) == Some(b"VP8X") && raw.get(20).is_none_or(|v| v & 2 != 0) {
        return Err(BAD);
    }
    let mut reader = ImageReader::with_format(Cursor::new(raw), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(max);
    limits.max_image_height = Some(max);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(|_| BAD)
}
fn encode_image(img: &DynamicImage, format: ImageFormat) -> Result<Vec<u8>> {
    let mut buf = Cursor::new(vec![]);
    img.write_to(&mut buf, format).map_err(|_| BAD)?;
    let raw = buf.into_inner();
    let verify = decode(&raw, format, 4096)?;
    if verify.width() != img.width()
        || verify.height() != img.height()
        || raw.len() > 16 * 1024 * 1024
    {
        return Err(BAD);
    }
    Ok(raw)
}
pub(super) fn store(folder: &Path, raw: &[u8], ext: &str) -> Result<String> {
    let token = digest(raw);
    let file = folder.join(format!("{token}.{ext}"));
    if !read(&file, MAX).is_ok_and(|b| b == raw) {
        write(&file, raw, true)?;
    }
    Ok(token)
}
pub(super) fn portrait(folder: &Path, raw: &[u8], card: bool, row: &mut Value) -> Result<()> {
    let img = decode(raw, Png, 4096)?;
    let (w, h) = (img.width(), img.height());
    if w.min(h) < 512
        || card && !(0.65..=0.8).contains(&(w as f64 / h as f64))
        || !img
            .as_rgba8()
            .is_some_and(|b| b.pixels().any(|x| x[3] >= 128))
    {
        return Err(BAD);
    }
    let full = encode_image(&img, WebP)?;
    let mut bytes = full.len();
    row["sha256"] = store(folder, &full, "webp")?.into();
    if card {
        let small = encode_image(&img.resize(144, 200, FilterType::Lanczos3), WebP)?;
        bytes += small.len();
        row["thumbnail"] = store(folder, &small, "webp")?.into();
    }
    row["bytes"] = bytes.into();
    Ok(())
}
pub(super) fn icon(raw: Vec<u8>, enemy: bool) -> Result<Vec<u8>> {
    if raw.len() as u64 > LIMIT {
        return Err(BAD);
    }
    if enemy && !raw.starts_with(b"\x89PNG") {
        let img = decode(&raw, WebP, 1024)?;
        let img = if img.width().max(img.height()) > 160 {
            img.thumbnail(160, 160)
        } else {
            img
        };
        return icon(encode_image(&img, Png)?, false);
    }
    let img = decode(&raw, Png, 1280)?;
    let (w, h) = (img.width(), img.height());
    if (w, h) != (1280, 1280) && (w.min(h) < 16 || w.max(h) > 1024) {
        return Err(BAD);
    }
    Ok(raw)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_transcode_and_repair() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let img = DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            512,
            720,
            image::Rgba([1, 2, 3, 255]),
        ));
        let mut raw = encode_image(&img, Png).unwrap();
        let mut row = json!({});
        portrait(root, &raw, true, &mut row).unwrap();
        assert!(release::image(root, &row["thumbnail"], "webp"));
        let file = root.join(format!("{}.webp", text(&row["sha256"]).unwrap()));
        let b = fs::read(&file).unwrap();
        let png = icon(b.clone(), true).unwrap();
        assert_eq!(decode(&png, Png, 160).unwrap().height(), 160);
        fs::write(&file, b"damaged").unwrap();
        assert!(!release::image(root, &row["sha256"], "webp"));
        store(root, &b, "webp").unwrap();
        assert_eq!(fs::read(file).unwrap(), b);
        raw[32] ^= 1;
        assert!(icon(raw, false).is_err());
        for n in [15, 16, 1280, 1300] {
            let raw = encode_image(&DynamicImage::new_rgba8(n, n), Png).unwrap();
            assert_eq!(icon(raw, false).is_ok(), matches!(n, 16 | 1280));
        }
        assert!(portrait(
            root,
            &encode_image(&DynamicImage::new_rgba8(512, 512), Png).unwrap(),
            false,
            &mut row
        )
        .is_err());
    }
}
