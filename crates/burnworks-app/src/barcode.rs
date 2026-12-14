//! Bar codes as shapes: QR (qrcodegen), Code 128, Code 39, EAN-13, EAN-8 (barcoders), and our own
//! Data Matrix, UPC-A and UPC-E.

use burnworks_core::checker::Pt;

pub mod datamatrix;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Code { Qr, DataMatrix, Code128, Code39, Ean13, Ean8, UpcA, UpcE }
pub const CODES: [(Code, &str); 8] = [(Code::Qr, "QR code"), (Code::DataMatrix, "Data Matrix"), (Code::Code128, "Code 128"), (Code::Code39, "Code 39"), (Code::Ean13, "EAN-13"), (Code::Ean8, "EAN-8"), (Code::UpcA, "UPC-A"), (Code::UpcE, "UPC-E")];

impl Code {
    /// Made of squares (true) or of bars (false).
    pub fn is_2d(self) -> bool { matches!(self, Code::Qr | Code::DataMatrix) }
    /// A short tip on what the code can hold.
    pub fn hint(self) -> &'static str {
        match self {
            Code::Qr => "Holds any text, like a web address.",
            Code::DataMatrix => "Holds any text in a small square. Good for tiny parts and tags.",
            Code::Code128 => "Letters, digits and punctuation.",
            Code::Code39 => "A-Z, 0-9 and - . $ / + % space.",
            Code::Ean13 => "12 digits; the check digit is added.",
            Code::Ean8 => "7 digits; the check digit is added.",
            Code::UpcA => "11 digits; the check digit is added. Or type all 12.",
            Code::UpcE => "6 digits (or 0 or 1 and then 6 digits); the check digit is added. Or type all 8.",
        }
    }
}

/// Settings for a bar code. `module` is the width of the thinnest bar (or one square) in mm.
/// `dm_size` is the Data Matrix size: 0 = the smallest square that fits, else 1 + an index into `datamatrix::SIZES`.
#[derive(Clone, Debug, PartialEq)]
pub struct Barcode { pub code: Code, pub text: String, pub module: f64, pub height: f64, pub ecc: u8, pub invert: bool, pub dm_size: usize }
impl Default for Barcode { fn default() -> Self { Barcode { code: Code::Qr, text: "https://example.com".into(), module: 0.6, height: 15.0, ecc: 1, invert: false, dm_size: 0 } } }

/// Names for the Data Matrix size picker, in `dm_size` order.
pub fn dm_size_names() -> Vec<String> { std::iter::once("Smallest that fits".to_string()).chain(datamatrix::SIZES.iter().map(|s| s.name())).collect() }

// ---- UPC-A and UPC-E ----

/// Left-hand odd-parity digit patterns (the right-hand ones are these inverted, the even-parity ones
/// are the right-hand ones reversed).
const UPC_L: [u8; 10] = [0b0001101, 0b0011001, 0b0010011, 0b0111101, 0b0100011, 0b0110001, 0b0101111, 0b0111011, 0b0110111, 0b0001011];
fn push_bits(out: &mut Vec<bool>, bits: u8, n: u32) { for i in (0..n).rev() { out.push(bits >> i & 1 == 1); } }
fn upc_digit(out: &mut Vec<bool>, d: u8, kind: char) {
    let l = UPC_L[d as usize];
    let r = !l & 0x7F;
    match kind { 'L' => push_bits(out, l, 7), 'R' => push_bits(out, r, 7), _ => push_bits(out, r.reverse_bits() >> 1, 7) }
}
/// The check digit of an 11-digit UPC-A number.
fn upc_check(d: &[u8]) -> u8 { let s: u32 = d.iter().enumerate().map(|(i, &v)| v as u32 * if i % 2 == 0 { 3 } else { 1 }).sum(); ((10 - s % 10) % 10) as u8 }
fn digits_of(text: &str, what: &str) -> Result<Vec<u8>, String> {
    let t: String = text.chars().filter(|c| *c != ' ').collect();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit()) { return Err(format!("{what} holds only digits.\n\nHow to fix it: type only the numbers 0 to 9.")); }
    Ok(t.bytes().map(|b| b - b'0').collect())
}
fn wrong_check(what: &str, want: u8, got: u8, short: usize) -> String {
    format!("The last digit (the check digit) of this {what} should be {want}, not {got}.\n\nHow to fix it: check the number for a typing mistake, or type only the first {short} digits and the check digit is added.")
}

/// UPC-A: 11 digits plus a check digit, as bars (95 modules).
pub fn upc_a(text: &str) -> Result<Vec<bool>, String> {
    let mut d = digits_of(text, "UPC-A")?;
    match d.len() {
        11 => d.push(upc_check(&d)),
        12 => { let c = upc_check(&d[..11]); if c != d[11] { return Err(wrong_check("UPC-A", c, d[11], 11)); } }
        n => return Err(format!("UPC-A needs 11 digits (or 12 with the check digit); this has {n}.\n\nHow to fix it: type 11 digits and the check digit is added.")),
    }
    let mut out = vec![];
    push_bits(&mut out, 0b101, 3);
    for &v in &d[..6] { upc_digit(&mut out, v, 'L'); }
    push_bits(&mut out, 0b01010, 5);
    for &v in &d[6..] { upc_digit(&mut out, v, 'R'); }
    push_bits(&mut out, 0b101, 3);
    Ok(out)
}

/// The full UPC-A number (11 digits, no check digit) that a UPC-E number (system digit and 6 digits) stands for.
fn upc_e_expand(ns: u8, d: &[u8]) -> Vec<u8> {
    let mut v = vec![ns, d[0], d[1]];
    match d[5] {
        0..=2 => v.extend([d[5], 0, 0, 0, 0, d[2], d[3], d[4]]),
        3 => v.extend([d[2], 0, 0, 0, 0, 0, d[3], d[4]]),
        4 => v.extend([d[2], d[3], 0, 0, 0, 0, 0, d[4]]),
        _ => v.extend([d[2], d[3], d[4], 0, 0, 0, 0, d[5]]),
    }
    v
}

/// UPC-E: number system 0 or 1, 6 digits, and a check digit hidden in the odd/even pattern (51 modules).
pub fn upc_e(text: &str) -> Result<Vec<bool>, String> {
    let d = digits_of(text, "UPC-E")?;
    let (ns, six, given) = match d.len() {
        6 => (0, &d[..], None),
        7 => (d[0], &d[1..], None),
        8 => (d[0], &d[1..7], Some(d[7])),
        n => return Err(format!("UPC-E needs 6 digits (or 7 starting with 0 or 1, or 8 with the check digit); this has {n}.\n\nHow to fix it: type the 6 digits and the check digit is added.")),
    };
    if ns > 1 { return Err(format!("A UPC-E number starts with 0 or 1, not {ns}.\n\nHow to fix it: start with 0 or 1, or type only the 6 middle digits.")); }
    let check = upc_check(&upc_e_expand(ns, six));
    if let Some(g) = given { if g != check { return Err(wrong_check("UPC-E", check, g, 7)); } }
    // Odd (L) or even (G) per digit, chosen by the check digit; number system 1 swaps them.
    const PARITY: [&str; 10] = ["EEEOOO", "EEOEOO", "EEOOEO", "EEOOOE", "EOEEOO", "EOOEEO", "EOOOEE", "EOEOEO", "EOEOOE", "EOOEOE"];
    let mut out = vec![];
    push_bits(&mut out, 0b101, 3);
    for (&v, p) in six.iter().zip(PARITY[check as usize].chars()) { upc_digit(&mut out, v, if (p == 'O') == (ns == 0) { 'L' } else { 'G' }); }
    push_bits(&mut out, 0b010101, 6);
    Ok(out)
}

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
        Code::DataMatrix => datamatrix::encode(&b.text, b.dm_size.checked_sub(1))?,
        Code::UpcA => vec![upc_a(&b.text)?],
        Code::UpcE => vec![upc_e(&b.text)?],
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
    let row_h = if b.code.is_2d() { b.module } else { b.height };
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
        // Quiet zone: 4 squares for QR, 2 for Data Matrix (1 is the least it needs), 10 bars' width for bar codes.
        let q = match b.code { Code::Qr => 4.0, Code::DataMatrix => 2.0, _ => 10.0 } * b.module;
        let qy = if b.code.is_2d() { q } else { b.module * 2.0 };
        out.insert(0, (rect(x0 - q, y0 + qy, w + 2.0 * q, h + 2.0 * qy), true));
    }
    Ok(out)
}
