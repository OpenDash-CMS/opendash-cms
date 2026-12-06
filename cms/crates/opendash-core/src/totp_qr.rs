//! Pure-Rust deterministic QR Code Model 2 SVG encoder (Byte mode, ECC Level M, Versions 1..=15).

use std::fmt::{self, Write};

pub const MAX_QR_BYTE_CAPACITY: usize = 412;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrError {
    EmptyData,
    PayloadTooLarge,
}

impl fmt::Display for QrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QrError::EmptyData => f.write_str("QR payload cannot be empty."),
            QrError::PayloadTooLarge => f.write_str("QR payload exceeds Version 15-M capacity."),
        }
    }
}

impl std::error::Error for QrError {}

struct VersionSpec {
    version: u8,
    ec_per_block: usize,
    g1_blocks: usize,
    g1_data: usize,
    g2_blocks: usize,
    g2_data: usize,
    max_bytes: usize,
    rem_bits: usize,
    align: &'static [usize],
}

const VERSIONS_M: &[VersionSpec] = &[
    VersionSpec { version: 1, ec_per_block: 10, g1_blocks: 1, g1_data: 16, g2_blocks: 0, g2_data: 0, max_bytes: 14, rem_bits: 0, align: &[] },
    VersionSpec { version: 2, ec_per_block: 16, g1_blocks: 1, g1_data: 28, g2_blocks: 0, g2_data: 0, max_bytes: 26, rem_bits: 7, align: &[6, 18] },
    VersionSpec { version: 3, ec_per_block: 26, g1_blocks: 1, g1_data: 44, g2_blocks: 0, g2_data: 0, max_bytes: 42, rem_bits: 7, align: &[6, 22] },
    VersionSpec { version: 4, ec_per_block: 18, g1_blocks: 2, g1_data: 32, g2_blocks: 0, g2_data: 0, max_bytes: 62, rem_bits: 7, align: &[6, 26] },
    VersionSpec { version: 5, ec_per_block: 24, g1_blocks: 2, g1_data: 43, g2_blocks: 0, g2_data: 0, max_bytes: 84, rem_bits: 7, align: &[6, 30] },
    VersionSpec { version: 6, ec_per_block: 16, g1_blocks: 4, g1_data: 27, g2_blocks: 0, g2_data: 0, max_bytes: 106, rem_bits: 7, align: &[6, 34] },
    VersionSpec { version: 7, ec_per_block: 18, g1_blocks: 4, g1_data: 31, g2_blocks: 0, g2_data: 0, max_bytes: 122, rem_bits: 0, align: &[6, 22, 38] },
    VersionSpec { version: 8, ec_per_block: 22, g1_blocks: 2, g1_data: 38, g2_blocks: 2, g2_data: 39, max_bytes: 152, rem_bits: 0, align: &[6, 24, 42] },
    VersionSpec { version: 9, ec_per_block: 22, g1_blocks: 3, g1_data: 36, g2_blocks: 2, g2_data: 37, max_bytes: 180, rem_bits: 0, align: &[6, 26, 46] },
    VersionSpec { version: 10, ec_per_block: 26, g1_blocks: 4, g1_data: 43, g2_blocks: 1, g2_data: 44, max_bytes: 213, rem_bits: 0, align: &[6, 28, 50] },
    VersionSpec { version: 11, ec_per_block: 30, g1_blocks: 1, g1_data: 50, g2_blocks: 4, g2_data: 51, max_bytes: 251, rem_bits: 0, align: &[6, 30, 54] },
    VersionSpec { version: 12, ec_per_block: 22, g1_blocks: 6, g1_data: 36, g2_blocks: 2, g2_data: 37, max_bytes: 287, rem_bits: 0, align: &[6, 32, 58] },
    VersionSpec { version: 13, ec_per_block: 22, g1_blocks: 8, g1_data: 37, g2_blocks: 1, g2_data: 38, max_bytes: 331, rem_bits: 0, align: &[6, 34, 62] },
    VersionSpec { version: 14, ec_per_block: 24, g1_blocks: 4, g1_data: 40, g2_blocks: 5, g2_data: 41, max_bytes: 362, rem_bits: 3, align: &[6, 26, 46, 66] },
    VersionSpec { version: 15, ec_per_block: 24, g1_blocks: 5, g1_data: 41, g2_blocks: 5, g2_data: 42, max_bytes: 412, rem_bits: 3, align: &[6, 26, 48, 70] },
];

struct BitWriter {
    bytes: Vec<u8>,
    bit_len: usize,
}

impl BitWriter {
    fn new(cap_bytes: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(cap_bytes),
            bit_len: 0,
        }
    }

    fn push_bits(&mut self, val: u32, count: u8) {
        for shift in (0..count).rev() {
            let bit = ((val >> shift) & 1) as u8;
            let byte_idx = self.bit_len / 8;
            let bit_off = 7 - (self.bit_len % 8);
            if byte_idx == self.bytes.len() {
                self.bytes.push(0);
            }
            self.bytes[byte_idx] |= bit << bit_off;
            self.bit_len += 1;
        }
    }
}

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut res = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            res ^= a;
        }
        let carry = (a & 0x80) != 0;
        a <<= 1;
        if carry {
            a ^= 0x1d;
        }
        b >>= 1;
    }
    res
}

fn rs_generator(degree: usize) -> Vec<u8> {
    let mut poly = vec![1u8];
    let mut root = 1u8;
    for _ in 0..degree {
        let mut next = vec![0u8; poly.len() + 1];
        for (i, &c) in poly.iter().enumerate() {
            next[i] ^= c;
            next[i + 1] ^= gf_mul(c, root);
        }
        poly = next;
        root = gf_mul(root, 2);
    }
    poly
}

fn rs_remainder(data: &[u8], ec_len: usize) -> Vec<u8> {
    let generator = rs_generator(ec_len);
    let mut rem = vec![0u8; ec_len];
    for &byte in data {
        let factor = byte ^ rem[0];
        rem.copy_within(1.., 0);
        rem[ec_len - 1] = 0;
        for (i, &g) in generator[1..].iter().enumerate() {
            rem[i] ^= gf_mul(g, factor);
        }
    }
    rem
}

fn encode_codewords(payload: &[u8], spec: &VersionSpec) -> Vec<u8> {
    let data_cw = spec.g1_blocks * spec.g1_data + spec.g2_blocks * spec.g2_data;
    let mut bw = BitWriter::new(data_cw);
    bw.push_bits(0b0100, 4);
    bw.push_bits(payload.len() as u32, if spec.version <= 9 { 8 } else { 16 });
    for &b in payload {
        bw.push_bits(u32::from(b), 8);
    }
    let term_bits = (data_cw * 8 - bw.bit_len).min(4);
    bw.push_bits(0, term_bits as u8);
    let pad_align = (8 - (bw.bit_len % 8)) % 8;
    bw.push_bits(0, pad_align as u8);
    let mut pad_idx = 0usize;
    while bw.bytes.len() < data_cw {
        bw.bytes.push(if pad_idx.is_multiple_of(2) { 0xec } else { 0x11 });
        pad_idx += 1;
    }

    let total_blocks = spec.g1_blocks + spec.g2_blocks;
    let mut data_blocks: Vec<&[u8]> = Vec::with_capacity(total_blocks);
    let mut ec_blocks: Vec<Vec<u8>> = Vec::with_capacity(total_blocks);
    let mut offset = 0usize;
    for i in 0..total_blocks {
        let len = if i < spec.g1_blocks { spec.g1_data } else { spec.g2_data };
        let blk = &bw.bytes[offset..offset + len];
        data_blocks.push(blk);
        ec_blocks.push(rs_remainder(blk, spec.ec_per_block));
        offset += len;
    }

    let max_k = spec.g1_data.max(spec.g2_data);
    let mut out = Vec::with_capacity(data_cw + total_blocks * spec.ec_per_block);
    for col in 0..max_k {
        for blk in &data_blocks {
            if let Some(&b) = blk.get(col) {
                out.push(b);
            }
        }
    }
    for col in 0..spec.ec_per_block {
        for ec in &ec_blocks {
            out.push(ec[col]);
        }
    }
    out
}

struct QrMatrix {
    size: usize,
    modules: Vec<bool>,
    is_func: Vec<bool>,
}

impl QrMatrix {
    fn new(size: usize) -> Self {
        Self {
            size,
            modules: vec![false; size * size],
            is_func: vec![false; size * size],
        }
    }

    fn set_func(&mut self, r: usize, c: usize, dark: bool) {
        let idx = r * self.size + c;
        self.modules[idx] = dark;
        self.is_func[idx] = true;
    }

    fn get(&self, r: usize, c: usize) -> bool {
        self.modules[r * self.size + c]
    }

    fn place_finder(&mut self, r0: usize, c0: usize) {
        let n = self.size;
        for dr in -1isize..=7 {
            for dc in -1isize..=7 {
                let r = r0 as isize + dr;
                let c = c0 as isize + dc;
                if r < 0 || c < 0 || r >= n as isize || c >= n as isize {
                    continue;
                }
                let dist = (dr - 3).abs().max((dc - 3).abs());
                let dark = dist != 2 && dist != 4;
                self.set_func(r as usize, c as usize, dark);
            }
        }
    }

    fn place_alignment(&mut self, r0: usize, c0: usize) {
        for dr in -2isize..=2 {
            for dc in -2isize..=2 {
                let dist = dr.abs().max(dc.abs());
                self.set_func((r0 as isize + dr) as usize, (c0 as isize + dc) as usize, dist != 1);
            }
        }
    }

    fn init_function_patterns(&mut self, spec: &VersionSpec) {
        let n = self.size;
        self.place_finder(0, 0);
        self.place_finder(0, n - 7);
        self.place_finder(n - 7, 0);

        for i in 8..n - 8 {
            let dark = i.is_multiple_of(2);
            self.set_func(6, i, dark);
            self.set_func(i, 6, dark);
        }

        for &r in spec.align {
            for &c in spec.align {
                if (r <= 8 && c <= 8) || (r <= 8 && c >= n - 9) || (r >= n - 9 && c <= 8) {
                    continue;
                }
                self.place_alignment(r, c);
            }
        }

        self.set_func(4 * usize::from(spec.version) + 9, 8, true);

        // Reserve format info strips (filled per candidate mask).
        for i in 0..9 {
            if i != 6 {
                self.set_func(8, i, false);
                self.set_func(i, 8, false);
            }
        }
        for i in 0..8 {
            self.set_func(8, n - 1 - i, false);
        }
        for i in 0..7 {
            self.set_func(n - 1 - i, 8, false);
        }

        if spec.version >= 7 {
            let mut rem = u32::from(spec.version) << 12;
            for shift in (0..6).rev() {
                if (rem & (1 << (shift + 12))) != 0 {
                    rem ^= 0x1f25 << shift;
                }
            }
            let bits = (u32::from(spec.version) << 12) | rem;
            for i in 0..18 {
                let dark = ((bits >> i) & 1) != 0;
                let a = i / 3;
                let b = n - 11 + (i % 3);
                self.set_func(a, b, dark);
                self.set_func(b, a, dark);
            }
        }
    }

    fn place_codewords(&mut self, codewords: &[u8], rem_bits: usize) {
        let n = self.size;
        let total_bits = codewords.len() * 8 + rem_bits;
        let mut bit_idx = 0usize;
        let mut right = n as isize - 1;
        let mut upward = true;
        while right >= 0 {
            if right == 6 {
                right -= 1;
            }
            for step in 0..n {
                let r = if upward { n - 1 - step } else { step };
                for dc in 0..2isize {
                    let c = (right - dc) as usize;
                    if self.is_func[r * n + c] {
                        continue;
                    }
                    let bit = if bit_idx < codewords.len() * 8 {
                        ((codewords[bit_idx / 8] >> (7 - (bit_idx % 8))) & 1) != 0
                    } else {
                        false
                    };
                    if bit_idx < total_bits {
                        self.modules[r * n + c] = bit;
                        bit_idx += 1;
                    }
                }
            }
            upward = !upward;
            right -= 2;
        }
    }

    fn write_format_bits(&mut self, mask: u8) {
        let data = u32::from(mask & 7); // ECC Level M = 00
        let mut rem = data << 10;
        for shift in (0..5).rev() {
            if (rem & (1 << (shift + 10))) != 0 {
                rem ^= 0x537 << shift;
            }
        }
        let bits = ((data << 10) | rem) ^ 0x5412;
        let n = self.size;
        for i in 0..6 {
            let dark = ((bits >> i) & 1) != 0;
            self.set_func(8, i, dark);
            self.set_func(n - 1 - i, 8, dark);
        }
        let b6 = ((bits >> 6) & 1) != 0;
        self.set_func(8, 7, b6);
        self.set_func(n - 7, 8, b6);
        let b7 = ((bits >> 7) & 1) != 0;
        self.set_func(8, 8, b7);
        self.set_func(8, n - 8, b7);
        let b8 = ((bits >> 8) & 1) != 0;
        self.set_func(7, 8, b8);
        self.set_func(8, n - 7, b8);
        for i in 9..15 {
            let dark = ((bits >> i) & 1) != 0;
            self.set_func(14 - i, 8, dark);
            self.set_func(8, n - 15 + i, dark);
        }
    }

    fn apply_mask(&mut self, mask: u8) {
        let n = self.size;
        for r in 0..n {
            for c in 0..n {
                if self.is_func[r * n + c] {
                    continue;
                }
                let invert = match mask {
                    0 => (r + c).is_multiple_of(2),
                    1 => r.is_multiple_of(2),
                    2 => c.is_multiple_of(3),
                    3 => (r + c).is_multiple_of(3),
                    4 => (r / 2 + c / 3).is_multiple_of(2),
                    5 => (r * c) % 2 + (r * c) % 3 == 0,
                    6 => ((r * c) % 2 + (r * c) % 3).is_multiple_of(2),
                    _ => ((r + c) % 2 + (r * c) % 3).is_multiple_of(2),
                };
                if invert {
                    self.modules[r * n + c] = !self.modules[r * n + c];
                }
            }
        }
    }

    fn penalty_score(&self) -> usize {
        let n = self.size;
        let mut score = 0usize;
        // N1: 5+ consecutive same-color modules in row or col
        for row_major in [true, false] {
            for a in 0..n {
                let mut run_color = false;
                let mut run_len = 0usize;
                for b in 0..n {
                    let color = if row_major { self.get(a, b) } else { self.get(b, a) };
                    if b == 0 || color != run_color {
                        run_color = color;
                        run_len = 1;
                    } else {
                        run_len += 1;
                        if run_len == 5 {
                            score += 3;
                        } else if run_len > 5 {
                            score += 1;
                        }
                    }
                }
            }
        }
        // N2: 2x2 same-color blocks
        for r in 0..n - 1 {
            for c in 0..n - 1 {
                let v = self.get(r, c);
                if v == self.get(r, c + 1) && v == self.get(r + 1, c) && v == self.get(r + 1, c + 1) {
                    score += 3;
                }
            }
        }
        // N3: 1:1:3:1:1 finder-like patterns
        const PAT_A: [bool; 11] = [true, false, true, true, true, false, true, false, false, false, false];
        const PAT_B: [bool; 11] = [false, false, false, false, true, false, true, true, true, false, true];
        for r in 0..n {
            for c in 0..=n.saturating_sub(11) {
                let matches_h = (0..11).all(|k| self.get(r, c + k) == PAT_A[k])
                    || (0..11).all(|k| self.get(r, c + k) == PAT_B[k]);
                if matches_h {
                    score += 40;
                }
                let matches_v = (0..11).all(|k| self.get(c + k, r) == PAT_A[k])
                    || (0..11).all(|k| self.get(c + k, r) == PAT_B[k]);
                if matches_v {
                    score += 40;
                }
            }
        }
        // N4: dark ratio balance
        let dark = self.modules.iter().filter(|&&m| m).count();
        let pct = (dark * 100) / (n * n);
        let diff = pct.abs_diff(50) / 5;
        score + diff * 10
    }
}

/// Encodes UTF-8 `data` into a deterministic Model 2 QR SVG (ECC Level M, 4-module quiet zone).
pub fn render_qr_svg(data: &str) -> Result<String, QrError> {
    let bytes = data.as_bytes();
    if bytes.is_empty() {
        return Err(QrError::EmptyData);
    }
    let spec = VERSIONS_M
        .iter()
        .find(|s| bytes.len() <= s.max_bytes)
        .ok_or(QrError::PayloadTooLarge)?;
    let size = 17 + 4 * usize::from(spec.version);
    let codewords = encode_codewords(bytes, spec);

    let mut base = QrMatrix::new(size);
    base.init_function_patterns(spec);
    base.place_codewords(&codewords, spec.rem_bits);

    let mut best_modules = Vec::new();
    let mut best_score = usize::MAX;
    for mask in 0u8..8 {
        let mut candidate = QrMatrix {
            size,
            modules: base.modules.clone(),
            is_func: base.is_func.clone(),
        };
        candidate.apply_mask(mask);
        candidate.write_format_bits(mask);
        let score = candidate.penalty_score();
        if score < best_score {
            best_score = score;
            best_modules = candidate.modules;
        }
    }

    let qz = 4usize;
    let view = size + qz * 2;
    let mut path = String::with_capacity(best_modules.len() * 6);
    for r in 0..size {
        for c in 0..size {
            if best_modules[r * size + c] {
                let _ = write!(path, "M{} {}h1v1h-1z", c + qz, r + qz);
            }
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {view} {view}\" shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"QR Code\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/><path d=\"{path}\" fill=\"#111111\"/></svg>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_v1_through_v15_and_enforces_limits() {
        assert_eq!(render_qr_svg("").unwrap_err(), QrError::EmptyData);
        let too_big = "a".repeat(MAX_QR_BYTE_CAPACITY + 1);
        assert_eq!(render_qr_svg(&too_big).unwrap_err(), QrError::PayloadTooLarge);

        let svg_small = render_qr_svg("otpauth://totp/OpenDash:admin?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=OpenDash&algorithm=SHA1&digits=6&period=30").unwrap();
        assert!(svg_small.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg_small.contains("viewBox=\"0 0 "));
        assert!(svg_small.contains("M4 4h1v1h-1z")); // top-left finder corner module

        let max_uri = "a".repeat(MAX_QR_BYTE_CAPACITY);
        let svg_v15 = render_qr_svg(&max_uri).unwrap();
        assert!(svg_v15.contains("viewBox=\"0 0 85 85\"")); // 77 + 8 quiet zone
    }
}
