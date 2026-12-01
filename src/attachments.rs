//! Attachments for the assistants: what files a message carries, each file in a form a model
//! can read (pictures, the text and pages of a PDF, the text of text files), and saving one
//! into the Downloads folder.
//!
//! Everything here is made from the stored raw message, so it works offline. The files were
//! written by whoever sent the email: callers label what comes back as untrusted.

use crate::mime;
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};

/// Pictures go to the model at most this many pixels on the long side; bigger ones are scaled
/// down where Windows can do it.
#[cfg_attr(not(windows), allow(dead_code))]
pub const LONG_SIDE: u32 = 1568;
/// The largest picture a model accepts, in bytes before base64.
pub const MAX_IMAGE: usize = 3_750_000;
/// Text taken out of one file, in characters.
pub const TEXT_BUDGET: usize = 60_000;
/// Pages of a PDF drawn as pictures in one call.
pub const MAX_PAGES: usize = 5;
/// A PDF up to this size is handed to the built-in assistant whole, for the model to read itself.
pub const WHOLE_PDF: usize = 10_000_000;
/// The most pages a model reads in one PDF.
const WHOLE_PDF_PAGES: usize = 100;

/// One attachment, opened for a model.
pub struct Opened {
    pub name: String,
    pub mime: String,
    /// How it was read and what was left out, for the model to pass on.
    pub notes: Vec<String>,
    pub text: Option<String>,
    /// (media type, bytes): the picture itself, or pages of a PDF.
    pub images: Vec<(String, Vec<u8>)>,
    /// The PDF itself, when the caller can hand it over whole and it is small enough.
    pub pdf: Option<Vec<u8>>,
}

/// What a model can get out of an attachment: "image", "pdf", "text" (text files and HTML),
/// or "" when it can only be saved.
pub fn readable_as(a: &mime::Attachment) -> &'static str {
    match a.kind {
        "" if is_html(&a.name, &a.mime) => "text",
        kind => kind,
    }
}

fn is_html(name: &str, declared: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    declared == "text/html" || lower.ends_with(".html") || lower.ends_with(".htm")
}

/// "3" or "2-6" (1-based, inclusive).
pub fn parse_pages(s: &str) -> Result<(usize, usize)> {
    let bad = || anyhow!("pages must be a page number or a range such as \"2-6\"");
    let (a, b) = match s.trim().split_once('-') {
        Some((a, b)) => (a.trim().parse().map_err(|_| bad())?, b.trim().parse().map_err(|_| bad())?),
        None => {
            let n = s.trim().parse().map_err(|_| bad())?;
            (n, n)
        }
    };
    if a == 0 || b < a {
        return Err(bad());
    }
    Ok((a, b))
}

/// Read one attachment for a model. `pages` limits a PDF to some of its pages; `whole_pdf`
/// says the caller can pass a PDF on as a document of its own (the Claude API can; MCP
/// clients cannot be relied on to), so it needn't be taken apart here.
pub fn open(name: String, declared: String, bytes: Vec<u8>, pages: Option<(usize, usize)>, whole_pdf: bool) -> Opened {
    let mut o = Opened { name, mime: declared, notes: vec![], text: None, images: vec![], pdf: None };
    let (kind, media) = mime::preview_kind(&o.name, &bytes);
    match kind {
        "image" => image(&mut o, media, bytes),
        "pdf" => pdf(&mut o, bytes, pages, whole_pdf),
        "text" => o.text = Some(clip(decode_text(&bytes), &mut o.notes)),
        _ if is_html(&o.name, &o.mime) => {
            let text = mail_parser::decoders::html::html_to_text(&decode_text(&bytes));
            o.notes.push("An HTML file: this is its text, with the markup taken out.".into());
            o.text = Some(clip(text, &mut o.notes));
        }
        _ => {
            let lower = o.name.to_ascii_lowercase();
            let office = [".docx", ".doc", ".xlsx", ".xls", ".pptx", ".ppt"].iter().any(|e| lower.ends_with(e));
            o.notes.push(if office {
                "Unibox cannot take the text out of Office files yet. Save it (save=true) to open it in another program.".into()
            } else {
                "Unibox cannot read this kind of file. Save it (save=true) to open it in another program.".into()
            });
        }
    }
    o
}

fn image(o: &mut Opened, media: &str, bytes: Vec<u8>) {
    #[cfg(windows)]
    match winrt::fit_image(&bytes, LONG_SIDE, MAX_IMAGE) {
        Ok(Some(smaller)) => {
            o.notes.push(format!("The picture was scaled down to at most {LONG_SIDE} pixels on its long side."));
            o.images.push(("image/jpeg".into(), smaller));
            return;
        }
        Ok(None) => {}
        Err(e) => o.notes.push(format!("The picture could not be scaled down ({e}).")),
    }
    if bytes.len() > MAX_IMAGE {
        o.notes.push("The picture is too big to pass on. Save it (save=true) to look at it another way.".into());
    } else {
        o.images.push((media.into(), bytes));
    }
}

fn pdf(o: &mut Opened, bytes: Vec<u8>, pages: Option<(usize, usize)>, whole_pdf: bool) {
    let texts = pdf_text(&bytes);
    let count = texts.as_ref().map(Vec::len);
    if whole_pdf && pages.is_none() && bytes.len() <= WHOLE_PDF && count.is_some_and(|n| n <= WHOLE_PDF_PAGES) {
        o.pdf = Some(bytes);
        return;
    }
    let (first, last) = pages.unwrap_or((1, usize::MAX));
    match &texts {
        Some(texts) => {
            let picked: Vec<String> = texts
                .iter()
                .enumerate()
                .filter(|(i, _)| (first..=last).contains(&(i + 1)))
                .map(|(i, t)| format!("--- Page {} ---\n{}", i + 1, t.trim()))
                .collect();
            o.notes.push(format!("The PDF has {} page(s).", texts.len()));
            if picked.iter().all(|p| p.lines().count() <= 1) {
                o.notes.push("Its pages carry no text, so it is probably scanned or a drawing: read the page pictures.".into());
            }
            o.text = Some(clip(picked.join("\n\n"), &mut o.notes));
        }
        None => o.notes.push("Its text could not be taken out.".into()),
    }
    let want = last.min(first.saturating_add(MAX_PAGES - 1));
    #[cfg(windows)]
    match winrt::pdf_pages(&bytes, first, want, LONG_SIDE) {
        Ok((total, drawn)) => {
            if !drawn.is_empty() {
                o.notes.push(format!("Pictures of pages {first}-{} follow.", first + drawn.len() - 1));
            }
            let end = if pages.is_some() { last.min(total) } else { total };
            if first + drawn.len() <= end {
                o.notes.push(format!(
                    "At most {MAX_PAGES} pages are drawn at a time: pass pages=\"{}-{}\" for the next ones.",
                    first + drawn.len(),
                    (first + drawn.len() + MAX_PAGES - 1).min(end)
                ));
            }
            o.images.extend(drawn.into_iter().map(|p| ("image/jpeg".to_string(), p)));
        }
        Err(e) => o.notes.push(format!("Its pages could not be drawn as pictures ({e}).")),
    }
    #[cfg(not(windows))]
    {
        let _ = want;
        o.notes.push("Pictures of the pages are only drawn on Windows.".into());
    }
}

/// The text of each page, or None when the file cannot be read. The PDF reader panics on some
/// malformed files; that must not take the app down.
fn pdf_text(bytes: &[u8]) -> Option<Vec<String>> {
    let owned = bytes.to_vec();
    std::panic::catch_unwind(move || pdf_extract::extract_text_from_mem_by_pages(&owned).ok()).ok().flatten()
}

/// UTF-8 if it is, else Shift_JIS if that decodes cleanly (common for Japanese CSV files),
/// else UTF-8 with the bad bytes replaced.
fn decode_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    if let Some(decode) = mail_parser::decoders::charsets::map::charset_decoder(b"shift_jis") {
        let s = decode(bytes);
        if !s.contains('\u{fffd}') {
            return s;
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn clip(text: String, notes: &mut Vec<String>) -> String {
    if text.chars().count() <= TEXT_BUDGET {
        return text;
    }
    notes.push(format!("The text is long, so only its first {TEXT_BUDGET} characters are here."));
    text.chars().take(TEXT_BUDGET).collect()
}

/// The Downloads folder, or a folder inside it. `sub` must be a plain folder name: an
/// assistant chooses it, perhaps steered by an email, so it never reaches anywhere else.
pub fn downloads(sub: Option<&str>) -> Result<PathBuf> {
    let dir = dirs::download_dir().ok_or_else(|| anyhow!("there is no Downloads folder"))?;
    let Some(sub) = sub.map(str::trim).filter(|s| !s.is_empty()) else { return Ok(dir) };
    if sub.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c)) || sub.trim_matches('.').is_empty() || sub.len() > 100 {
        bail!("folder must be a plain folder name inside Downloads, such as \"House\"");
    }
    let dir = dir.join(sub.trim_end_matches(['.', ' ']));
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Write `bytes` into `dir` under the attachment's name, cleaned of anything Windows rejects
/// and of folders, and numbered rather than overwriting a file that is already there.
pub fn save_into(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf> {
    let clean: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let clean = clean.trim_matches(|c| c == '.' || c == ' ').to_string();
    let clean = if clean.is_empty() { "attachment".to_string() } else { clean };
    let (stem, ext) = match clean.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (clean.clone(), String::new()),
    };
    let mut path = dir.join(&clean);
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// Drawing PDF pages and scaling pictures, with what Windows has built in.
#[cfg(windows)]
mod winrt {
    use windows::core::Result;
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
        ColorManagementMode, ExifOrientationMode,
    };
    use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};

    fn stream_of(bytes: &[u8]) -> Result<InMemoryRandomAccessStream> {
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream)?;
        writer.WriteBytes(bytes)?;
        writer.StoreAsync()?.join()?;
        writer.FlushAsync()?.join()?;
        writer.DetachStream()?;
        stream.Seek(0)?;
        Ok(stream)
    }

    fn bytes_of(stream: &InMemoryRandomAccessStream) -> Result<Vec<u8>> {
        let size = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(size)?.join()?;
        let mut out = vec![0; size as usize];
        reader.ReadBytes(&mut out)?;
        Ok(out)
    }

    /// The number of pages, and pages `first..=last` (1-based) as JPEGs.
    pub fn pdf_pages(pdf: &[u8], first: usize, last: usize, long_side: u32) -> Result<(usize, Vec<Vec<u8>>)> {
        let doc = PdfDocument::LoadFromStreamAsync(&stream_of(pdf)?)?.join()?;
        let count = doc.PageCount()? as usize;
        let mut out = Vec::new();
        for n in first..=last.min(count) {
            let page = doc.GetPage((n - 1) as u32)?;
            let size = page.Size()?;
            let options = PdfPageRenderOptions::new()?;
            if size.Width >= size.Height {
                options.SetDestinationWidth(long_side)?;
            } else {
                options.SetDestinationHeight(long_side)?;
            }
            options.SetBitmapEncoderId(BitmapEncoder::JpegEncoderId()?)?;
            let target = InMemoryRandomAccessStream::new()?;
            page.RenderWithOptionsToStreamAsync(&target, &options)?.join()?;
            out.push(bytes_of(&target)?);
        }
        Ok((count, out))
    }

    /// The picture as a smaller JPEG, or None when it already fits.
    pub fn fit_image(bytes: &[u8], long_side: u32, max_bytes: usize) -> Result<Option<Vec<u8>>> {
        let decoder = BitmapDecoder::CreateAsync(&stream_of(bytes)?)?.join()?;
        let (w, h) = (decoder.PixelWidth()?, decoder.PixelHeight()?);
        if w.max(h) <= long_side && bytes.len() <= max_bytes {
            return Ok(None);
        }
        let scale = (long_side as f64 / w.max(h) as f64).min(1.0);
        let transform = BitmapTransform::new()?;
        transform.SetScaledWidth(((w as f64 * scale).round() as u32).max(1))?;
        transform.SetScaledHeight(((h as f64 * scale).round() as u32).max(1))?;
        transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
        let bitmap = decoder
            .GetSoftwareBitmapTransformedAsync(
                BitmapPixelFormat::Bgra8,
                BitmapAlphaMode::Ignore,
                &transform,
                ExifOrientationMode::RespectExifOrientation,
                ColorManagementMode::ColorManageToSRgb,
            )?
            .join()?;
        let target = InMemoryRandomAccessStream::new()?;
        let encoder = BitmapEncoder::CreateAsync(BitmapEncoder::JpegEncoderId()?, &target)?.join()?;
        encoder.SetSoftwareBitmap(&bitmap)?;
        encoder.FlushAsync()?.join()?;
        Ok(Some(bytes_of(&target)?))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A one-page PDF saying `text`, with a correct cross-reference table.
    pub(crate) fn tiny_pdf(text: &str) -> Vec<u8> {
        let stream = format!("BT /F1 24 Tf 72 720 Td ({text}) Tj ET");
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_string(),
            format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        ];
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
        for at in offsets {
            out.extend(format!("{at:010} 00000 n \n").as_bytes());
        }
        out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
        out
    }

    #[test]
    fn page_ranges() {
        assert_eq!(parse_pages("3").unwrap(), (3, 3));
        assert_eq!(parse_pages(" 2 - 6 ").unwrap(), (2, 6));
        assert!(parse_pages("0").is_err() && parse_pages("5-2").is_err() && parse_pages("all").is_err());
    }

    #[test]
    fn pdf_text_comes_out() {
        let o = open("rules.pdf".into(), "application/pdf".into(), tiny_pdf("Building rules"), None, false);
        let text = o.text.unwrap();
        assert!(text.contains("--- Page 1 ---") && text.contains("Building rules"), "{text}");
        assert!(o.notes.iter().any(|n| n.contains("1 page")));
        // the built-in assistant gets a small PDF whole
        let o = open("rules.pdf".into(), "application/pdf".into(), tiny_pdf("Building rules"), None, true);
        assert!(o.pdf.is_some() && o.text.is_none());
        // a page range is always taken apart, and pages past the end are simply not there
        let o = open("rules.pdf".into(), "application/pdf".into(), tiny_pdf("Building rules"), Some((2, 3)), true);
        assert!(o.pdf.is_none() && !o.text.unwrap().contains("Building rules"));
        // a file that only claims to be a PDF is reported, not a crash
        let o = open("fake.pdf".into(), "application/pdf".into(), b"%PDF-1.4 nothing here".to_vec(), None, false);
        assert!(o.text.is_none() && o.notes.iter().any(|n| n.contains("could not be taken out")));
    }

    #[test]
    fn text_files_and_pictures() {
        let o = open("notes.txt".into(), "text/plain".into(), "\u{feff}hello".as_bytes().to_vec(), None, false);
        assert_eq!(o.text.as_deref(), Some("hello"));
        // 見積 in Shift_JIS
        let o = open("見積.csv".into(), "text/csv".into(), vec![0x8c, 0xa9, 0x90, 0xcf, b',', b'1'], None, false);
        assert_eq!(o.text.as_deref(), Some("見積,1"));
        let o = open("page.html".into(), "text/html".into(), b"<p>Hi <b>there</b></p><script>x</script>".to_vec(), None, false);
        assert!(o.text.unwrap().contains("Hi there"));
        let png = b"\x89PNG\r\n\x1a\n0000".to_vec();
        let o = open("a.png".into(), "image/png".into(), png.clone(), None, false);
        #[cfg(not(windows))]
        assert_eq!(o.images, vec![("image/png".to_string(), png)]);
        let o2 = open("plan.docx".into(), "application/octet-stream".into(), b"PK\x03\x04".to_vec(), None, false);
        assert!(o2.text.is_none() && o2.images.is_empty() && o2.notes[0].contains("Office"));
        let _ = o;
        let listed = |name: &str, mime: &str, kind| mime::Attachment { index: 0, name: name.into(), mime: mime.into(), size: 1, kind };
        assert_eq!(readable_as(&listed("page.html", "text/html", "")), "text");
        assert_eq!(readable_as(&listed("x.bin", "application/octet-stream", "")), "");
        assert_eq!(readable_as(&listed("a.pdf", "application/pdf", "pdf")), "pdf");
    }

    /// Runs only in a Windows build of the tests (`cargo test --target x86_64-pc-windows-gnullvm`).
    #[cfg(windows)]
    #[test]
    fn windows_draws_pages_and_scales_pictures() {
        let (count, pages) = winrt::pdf_pages(&tiny_pdf("Plumbing"), 1, 3, 3000).unwrap();
        assert_eq!((count, pages.len()), (1, 1));
        assert!(pages[0].starts_with(b"\xff\xd8\xff"));
        // a picture bigger than a model takes comes back smaller, one that fits is left alone
        let smaller = winrt::fit_image(&pages[0], LONG_SIDE, MAX_IMAGE).unwrap().unwrap();
        assert!(smaller.starts_with(b"\xff\xd8\xff") && smaller.len() < pages[0].len());
        assert!(winrt::fit_image(&smaller, LONG_SIDE, MAX_IMAGE).unwrap().is_none());
        let o = open("plan.pdf".into(), "application/pdf".into(), tiny_pdf("Plumbing"), None, false);
        assert_eq!(o.images.len(), 1, "{:?}", o.notes);
    }

    #[test]
    fn saving_stays_inside_the_folder_and_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("unibox-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = save_into(&dir, "../../evil\\plan.pdf", b"1").unwrap();
        assert_eq!(a.parent().unwrap(), dir);
        assert_eq!(a.file_name().unwrap(), "_.._evil_plan.pdf");
        let b = save_into(&dir, "../../evil\\plan.pdf", b"2").unwrap();
        assert_eq!(b.file_name().unwrap(), "_.._evil_plan (1).pdf");
        assert_eq!(std::fs::read(&a).unwrap(), b"1");
        std::fs::remove_dir_all(&dir).unwrap();
        for bad in ["..", "a/b", "C:\\x", "..\\up"] {
            assert!(downloads(Some(bad)).is_err(), "{bad}");
        }
    }
}
