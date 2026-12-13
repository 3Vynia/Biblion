//! DjVu: scanned books. Pages are drawn here, one at a time, and shown in the
//! page reader.

use std::path::Path;

use djvu_rs::Document;

use super::Extracted;
use crate::{Error, Metadata, Result};

const MAX_BYTES: u64 = 1024 * 1024 * 1024;
/// Page width in pixels: sharp on a large screen, and quick to draw.
const WIDTH: u32 = 1800;

fn open(path: &Path) -> Result<Document> {
    Document::from_bytes(super::read_file(path, MAX_BYTES)?).map_err(|e| Error::corrupt("djvu", e))
}

pub fn page_count(path: &Path) -> Result<usize> {
    Ok(open(path)?.page_count())
}

/// A page as JPEG.
pub fn read_page(path: &Path, index: usize) -> Result<Vec<u8>> {
    let doc = open(path)?;
    if index >= doc.page_count() {
        return Err(Error::NotFound(format!("page {index}")));
    }
    draw(&doc, index, WIDTH)
}

fn draw(doc: &Document, index: usize, width: u32) -> Result<Vec<u8>> {
    let bad = |e: &dyn std::fmt::Display| Error::corrupt("djvu", e);
    let page = doc.page(index).map_err(|e| bad(&e))?;
    let (w, h) = (page.display_width().max(1), page.display_height().max(1));
    let width = width.min(w);
    let height = (u64::from(h) * u64::from(width) / u64::from(w)).clamp(1, 12_000) as u32;
    let image = page.render_to_size(width, height).map_err(|e| bad(&e))?;
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 88)
        .encode(&image.data, image.width as u16, image.height as u16, jpeg_encoder::ColorType::Rgba)
        .map_err(|e| bad(&e))?;
    Ok(out)
}

pub fn extract(path: &Path) -> Result<Extracted> {
    let doc = open(path)?;
    let mut m = Metadata { page_count: Some(doc.page_count() as u32), format_version: Some("DjVu".into()), ..Default::default() };
    if let Ok(Some(d)) = doc.inner().metadata() {
        m.title = d.title;
        m.authors = d.author.into_iter().collect();
        m.publisher = d.publisher;
        m.published = d.year;
        m.description = d.subject;
        m.tags = d.keywords.map(|k| k.split([',', ';']).map(|t| t.trim().to_owned()).collect()).unwrap_or_default();
    }
    let cover = (doc.page_count() > 0).then(|| draw(&doc, 0, 900).ok()).flatten();
    Ok(Extracted { metadata: m, cover })
}
