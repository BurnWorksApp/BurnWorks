//! Data Matrix (ECC 200), written from the published description of the symbol: ASCII encodation,
//! Reed-Solomon error correction over GF(256) (polynomial 0x12D), block interleaving, the diagonal
//! module placement, and the finder L with its clock track round every data region.

/// One symbol size. `reg_rows` x `reg_cols` is the size of one data region (inside its finder border).
#[derive(Clone, Copy, Debug)]
pub struct Size { pub rows: usize, pub cols: usize, pub reg_rows: usize, pub reg_cols: usize, pub data: usize, pub ecc: usize, pub blocks: usize }

const fn sz(rows: usize, cols: usize, reg_rows: usize, reg_cols: usize, data: usize, ecc: usize, blocks: usize) -> Size { Size { rows, cols, reg_rows, reg_cols, data, ecc, blocks } }

/// Every ECC 200 size: the 24 squares, smallest first, then the 6 rectangles.
pub const SIZES: [Size; 30] = [
    sz(10, 10, 8, 8, 3, 5, 1), sz(12, 12, 10, 10, 5, 7, 1), sz(14, 14, 12, 12, 8, 10, 1), sz(16, 16, 14, 14, 12, 12, 1),
    sz(18, 18, 16, 16, 18, 14, 1), sz(20, 20, 18, 18, 22, 18, 1), sz(22, 22, 20, 20, 30, 20, 1), sz(24, 24, 22, 22, 36, 24, 1),
    sz(26, 26, 24, 24, 44, 28, 1), sz(32, 32, 14, 14, 62, 36, 1), sz(36, 36, 16, 16, 86, 42, 1), sz(40, 40, 18, 18, 114, 48, 1),
    sz(44, 44, 20, 20, 144, 56, 1), sz(48, 48, 22, 22, 174, 68, 1), sz(52, 52, 24, 24, 204, 84, 2), sz(64, 64, 14, 14, 280, 112, 2),
    sz(72, 72, 16, 16, 368, 144, 4), sz(80, 80, 18, 18, 456, 192, 4), sz(88, 88, 20, 20, 576, 224, 4), sz(96, 96, 22, 22, 696, 272, 4),
    sz(104, 104, 24, 24, 816, 336, 6), sz(120, 120, 18, 18, 1050, 408, 6), sz(132, 132, 20, 20, 1304, 496, 8), sz(144, 144, 22, 22, 1558, 620, 10),
    sz(8, 18, 6, 16, 5, 7, 1), sz(8, 32, 6, 14, 10, 11, 1), sz(12, 26, 10, 24, 16, 14, 1), sz(12, 36, 10, 16, 22, 18, 1),
    sz(16, 36, 14, 16, 32, 24, 1), sz(16, 48, 14, 22, 49, 28, 1),
];
/// How many of `SIZES` are squares (the rest are rectangles).
pub const SQUARES: usize = 24;

impl Size {
    /// Rows and columns of the mapping matrix (all data regions put together, without their borders).
    pub fn mapping(&self) -> (usize, usize) { (self.rows / (self.reg_rows + 2) * self.reg_rows, self.cols / (self.reg_cols + 2) * self.reg_cols) }
    pub fn name(&self) -> String { if self.rows == self.cols { format!("{} x {}", self.rows, self.cols) } else { format!("{} x {} (long)", self.rows, self.cols) } }
}

// ---- GF(256) with polynomial 0x12D and generator 2 ----

const fn tables() -> ([u8; 256], [u8; 256]) {
    let (mut exp, mut log) = ([0u8; 256], [0u8; 256]);
    let (mut x, mut i) = (1u16, 0usize);
    while i < 255 {
        exp[i] = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if x & 0x100 != 0 { x ^= 0x12D; }
        i += 1;
    }
    exp[255] = exp[0];
    (exp, log)
}
const GF: ([u8; 256], [u8; 256]) = tables();

pub(crate) fn gf_mul(a: u8, b: u8) -> u8 { if a == 0 || b == 0 { 0 } else { GF.0[(GF.1[a as usize] as usize + GF.1[b as usize] as usize) % 255] } }
pub(crate) fn gf_pow2(i: usize) -> u8 { GF.0[i % 255] }

/// The generator polynomial (x + 2^1)(x + 2^2)...(x + 2^n), highest power first (the first is always 1).
pub(crate) fn generator(n: usize) -> Vec<u8> {
    let mut g = vec![1u8];
    for i in 1..=n {
        let a = gf_pow2(i);
        let mut next = vec![0u8; g.len() + 1];
        for (j, &c) in g.iter().enumerate() { next[j] ^= c; next[j + 1] ^= gf_mul(c, a); }
        g = next;
    }
    g
}

/// The `n` error correction codewords for one block of data.
pub(crate) fn rs_ecc(data: &[u8], n: usize) -> Vec<u8> {
    let g = generator(n);
    let mut r = vec![0u8; n];
    for &d in data {
        let f = d ^ r[0];
        r.rotate_left(1);
        r[n - 1] = 0;
        for i in 0..n { r[i] ^= gf_mul(g[i + 1], f); }
    }
    r
}

// ---- Encodation ----

/// ASCII encodation: two digits share a codeword, bytes 128-255 go after an Upper Shift (235).
pub(crate) fn ascii(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_digit() && bytes.get(i + 1).is_some_and(|d| d.is_ascii_digit()) {
            out.push(130 + (c - b'0') * 10 + (bytes[i + 1] - b'0'));
            i += 2;
            continue;
        }
        if c >= 128 { out.extend([235, c - 127]); } else { out.push(c + 1); }
        i += 1;
    }
    out
}

/// The text as codewords. Text with only Latin-1 letters is sent as it is; anything else (like emoji or
/// Greek) is sent as UTF-8 behind an ECI 26 mark so scanners know how to read it.
pub(crate) fn text_codewords(text: &str) -> Vec<u8> {
    if text.chars().all(|c| (c as u32) < 256) {
        ascii(&text.chars().map(|c| c as u8).collect::<Vec<u8>>())
    } else {
        let mut v = vec![241, 27];
        v.extend(ascii(text.as_bytes()));
        v
    }
}

/// Fills the rest of the symbol: one plain pad (129), then pads scrambled by their position.
pub(crate) fn pad(cw: &mut Vec<u8>, cap: usize) {
    if cw.len() < cap { cw.push(129); }
    while cw.len() < cap {
        let pos = cw.len() + 1;
        let v = 129 + (149 * pos) % 253 + 1;
        cw.push(if v > 254 { v - 254 } else { v } as u8);
    }
}

/// Data plus error correction, interleaved over the blocks: codeword i of the data belongs to block
/// i mod blocks, and the check codewords follow in the same round-robin order.
pub(crate) fn with_ecc(s: &Size, data: &[u8]) -> Vec<u8> {
    let (nb, per) = (s.blocks, s.ecc / s.blocks);
    let mut out = data.to_vec();
    out.resize(s.data + s.ecc, 0);
    for b in 0..nb {
        let block: Vec<u8> = data.iter().skip(b).step_by(nb).copied().collect();
        for (j, e) in rs_ecc(&block, per).into_iter().enumerate() { out[s.data + j * nb + b] = e; }
    }
    out
}

// ---- Module placement ----

pub(crate) const UNSET: i32 = -1;
pub(crate) const LIGHT: i32 = -2;
pub(crate) const DARK: i32 = -3;

fn put(a: &mut [i32], n: i32, m: i32, mut r: i32, mut c: i32, v: i32) {
    if r < 0 { r += n; c += 4 - ((n + 4) % 8); }
    if c < 0 { c += m; r += 4 - ((m + 4) % 8); }
    a[(r * m + c) as usize] = v;
}

/// Where each bit goes in the mapping matrix: codeword * 8 + bit (bit 0 is the highest), or LIGHT/DARK
/// for the fixed corner modules that some sizes have left over.
pub(crate) fn placement(nrow: usize, ncol: usize) -> Vec<i32> {
    let (n, m) = (nrow as i32, ncol as i32);
    let mut a = vec![UNSET; nrow * ncol];
    let unset = |a: &[i32], r: i32, c: i32| r >= 0 && r < n && c >= 0 && c < m && a[(r * m + c) as usize] == UNSET;
    let utah = |a: &mut [i32], r: i32, c: i32, ch: i32| {
        for (k, (dr, dc)) in [(-2, -2), (-2, -1), (-1, -2), (-1, -1), (-1, 0), (0, -2), (0, -1), (0, 0)].into_iter().enumerate() { put(a, n, m, r + dr, c + dc, ch * 8 + k as i32); }
    };
    let corner = |a: &mut [i32], cells: [(i32, i32); 8], ch: i32| for (k, (r, c)) in cells.into_iter().enumerate() { put(a, n, m, r, c, ch * 8 + k as i32); };
    let (mut row, mut col, mut ch) = (4i32, 0i32, 0i32);
    loop {
        if row == n && col == 0 { corner(&mut a, [(n - 1, 0), (n - 1, 1), (n - 1, 2), (0, m - 2), (0, m - 1), (1, m - 1), (2, m - 1), (3, m - 1)], ch); ch += 1; }
        if row == n - 2 && col == 0 && m % 4 != 0 { corner(&mut a, [(n - 3, 0), (n - 2, 0), (n - 1, 0), (0, m - 4), (0, m - 3), (0, m - 2), (0, m - 1), (1, m - 1)], ch); ch += 1; }
        if row == n - 2 && col == 0 && m % 8 == 4 { corner(&mut a, [(n - 3, 0), (n - 2, 0), (n - 1, 0), (0, m - 2), (0, m - 1), (1, m - 1), (2, m - 1), (3, m - 1)], ch); ch += 1; }
        if row == n + 4 && col == 2 && m % 8 == 0 { corner(&mut a, [(n - 1, 0), (n - 1, m - 1), (0, m - 3), (0, m - 2), (0, m - 1), (1, m - 3), (1, m - 2), (1, m - 1)], ch); ch += 1; }
        // Up and to the right...
        loop {
            if row < n && col >= 0 && unset(&a, row, col) { utah(&mut a, row, col, ch); ch += 1; }
            row -= 2;
            col += 2;
            if !(row >= 0 && col < m) { break; }
        }
        row += 1;
        col += 3;
        // ...then down and to the left.
        loop {
            if row >= 0 && col < m && unset(&a, row, col) { utah(&mut a, row, col, ch); ch += 1; }
            row += 2;
            col -= 2;
            if !(row < n && col >= 0) { break; }
        }
        row += 3;
        col += 1;
        if !(row < n || col < m) { break; }
    }
    let last = nrow * ncol - 1;
    if a[last] == UNSET {
        a[last] = DARK;
        a[last - ncol - 1] = DARK;
        a[last - 1] = LIGHT;
        a[last - ncol] = LIGHT;
    }
    a
}

/// The finished symbol, top row first, `true` = dark.
pub(crate) fn matrix(s: &Size, cws: &[u8]) -> Vec<Vec<bool>> {
    let (rr, rc) = (s.reg_rows, s.reg_cols);
    let (_, ncol) = s.mapping();
    let map = placement(s.mapping().0, ncol);
    (0..s.rows).map(|y| (0..s.cols).map(|x| {
        let (yr, xr) = (y % (rr + 2), x % (rc + 2));
        if yr == rr + 1 || xr == 0 { true } // solid bottom and left: the finder L
        else if yr == 0 { xr % 2 == 0 } // clock track along the top
        else if xr == rc + 1 { yr % 2 == 1 } // and down the right
        else {
            match map[(y / (rr + 2) * rr + yr - 1) * ncol + x / (rc + 2) * rc + xr - 1] {
                DARK => true,
                v if v < 0 => false,
                v => cws[v as usize / 8] >> (7 - v % 8) & 1 == 1,
            }
        }
    }).collect()).collect()
}

/// Makes the symbol. `size` is an index into `SIZES`, or None for the smallest square that fits.
pub fn encode(text: &str, size: Option<usize>) -> Result<Vec<Vec<bool>>, String> {
    let mut cw = text_codewords(text);
    let n = cw.len();
    let s = match size {
        Some(i) => {
            let s = *SIZES.get(i).ok_or("That Data Matrix size does not exist.\n\nHow to fix it: pick a size from the list.")?;
            if n > s.data {
                return Err(match SIZES.iter().filter(|t| t.data >= n && (i < SQUARES) == (t.rows == t.cols)).min_by_key(|t| t.data) {
                    Some(t) => format!("That text does not fit in a {} Data Matrix; it needs at least {}.\n\nHow to fix it: pick a bigger size, or \"Smallest that fits\".", s.name(), t.name()),
                    None => format!("That text does not fit in a {} Data Matrix.\n\nHow to fix it: use less text, or pick \"Smallest that fits\".", s.name()),
                });
            }
            s
        }
        None => *SIZES[..SQUARES].iter().find(|s| s.data >= n).ok_or(format!("That is too much text for a Data Matrix code ({n} codewords; the biggest holds 1558, which is about 1550 letters or 3100 digits).\n\nHow to fix it: use less text, or use a QR code."))?,
    };
    pad(&mut cw, s.data);
    Ok(matrix(&s, &with_ecc(&s, &cw)))
}
