//! Bar codes as shapes: QR (qrcodegen) and Code 128, Code 39, EAN-13, EAN-8 (barcoders).

use burnworks_core::checker::Pt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Code { Qr, Code128, Code39, Ean13, Ean8 }
pub const CODES: [(Code, &str); 5] = [(Code::Qr, "QR code"), (Code::Code128, "Code 128"), (Code::Code39, "Code 39"), (Code::Ean13, "EAN-13"), (Code::Ean8, "EAN-8")];

/// Settings for a bar code. `module` is the width of the thinnest bar (or one QR square) in mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Barcode { pub code: Code, pub text: String, pub module: f64, pub height: f64, pub ecc: u8, pub invert: bool }
impl Default for Barcode { fn default() -> Self { Barcode { code: Code::Qr, text: "https://example.com".into(), module: 0.6, height: 15.0, ecc: 1, invert: false } } }

/// Dark squares or bars as closed outlines, centred on (0, 0). With `invert`, the code is cut out of a solid
/// block (for dark materials, where the burned part looks light).
pub fn shapes(b: &Barcode) -> Result<Vec<(Vec<Pt>, bool)>, String> {
    if !(b.module >= 0.05 && b.module <= 50.0) || !(b.height >= 0.5 && b.height <= 1000.0) { return Err("The bar width or height is out of range.\n\nHow to fix it: use a bar width of 0.05 to 50 mm and a height of 0.5 to 1000 mm.".into()); }
    if b.text.is_empty() || b.text.len() > 2000 { return Err("Type what the code should say.".into()); }
    // Rows of modules, top row first.
    let rows: Vec<Vec<bool>> = match b.code {
        Code::Qr => {
            use qrcodegen::{QrCode, QrCodeEcc};
            let ecc = [QrCodeEcc::Low, QrCodeEcc::Medium, QrCodeEcc::Quartile, QrCodeEcc::High][b.ecc.min(3) as usize];
            let q = QrCode::encode_text(&b.text, ecc).map_err(|_| "That is too much text for a QR code.\n\nHow to fix it: use less text, or a lower error correction level.".to_string())?;
            let n = q.size();
            (0..n).map(|y| (0..n).map(|x| q.get_module(x, y)).collect()).collect()
        }
        _ => {
            let bars: Vec<u8> = match b.code {
                Code::Code128 => {
                    // Character set B (letters, digits and punctuation) unless the text picks a set itself.
                    let t = if b.text.starts_with(['\u{00C0}', '\u{0181}', '\u{0106}']) { b.text.clone() } else { format!("\u{0181}{}", b.text) };
                    barcoders::sym::code128::Code128::new(t).map_err(|e| format!("Code 128 cannot hold that ({e:?}).")).map(|c| c.encode())?
                }
                Code::Code39 => barcoders::sym::code39::Code39::new(b.text.to_uppercase()).map_err(|e| format!("Code 39 holds only A-Z, 0-9 and - . $ / + % space ({e:?}).")).map(|c| c.encode())?,
                Code::Ean13 => barcoders::sym::ean13::EAN13::new(&b.text).map_err(|e| format!("EAN-13 needs 12 digits (the check digit is added) ({e:?}).")).map(|c| c.encode())?,
                _ => barcoders::sym::ean8::EAN8::new(&b.text).map_err(|e| format!("EAN-8 needs 7 digits (the check digit is added) ({e:?}).")).map(|c| c.encode())?,
            };
            vec![bars.into_iter().map(|v| v == 1).collect()]
        }
    };
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if cols == 0 { return Err("Nothing to make.".into()); }
    let row_h = if b.code == Code::Qr { b.module } else { b.height };
    let (w, h) = (cols as f64 * b.module, rows.len() as f64 * row_h);
    let (x0, y0) = (-w / 2.0, h / 2.0);
    let rect = |x: f64, y: f64, ww: f64, hh: f64| vec![(x, y - hh), (x + ww, y - hh), (x + ww, y), (x, y)];
    let mut out = vec![];
    for (r, row) in rows.iter().enumerate() {
        let mut c = 0;
        while c < row.len() {
            if !row[c] { c += 1; continue; }
            let start = c;
            while c < row.len() && row[c] { c += 1; }
            out.push((rect(x0 + start as f64 * b.module, y0 - r as f64 * row_h, (c - start) as f64 * b.module, row_h), true));
        }
    }
    if b.invert {
        // A quiet border round the code, then the bars as holes.
        let q = if b.code == Code::Qr { 4.0 } else { 10.0 } * b.module;
        out.insert(0, (rect(x0 - q, y0 + if b.code == Code::Qr { q } else { b.module * 2.0 }, w + 2.0 * q, h + if b.code == Code::Qr { 2.0 * q } else { b.module * 4.0 }), true));
    }
    Ok(out)
}
