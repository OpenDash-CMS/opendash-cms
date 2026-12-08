/// Pure-Rust ISO/IEC 18004 QR Code encoder (Byte mode, ECC Level M, Versions 1..=10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    pub version: u8,
    pub size: usize,
    pub modules: Vec<bool>,
}

impl QrMatrix {
    pub fn get(&self, x: usize, y: usize) -> bool {
        self.modules[y * self.size + x]
    }
}

// Level M params: (version, data_cap, ec_per_block, g1_blocks, g1_dc, g2_blocks, g2_dc)
const VERSION_M_SPECS: [(u8, usize, usize, usize, usize, usize, usize); 10] = [
    (1, 16, 10, 1, 16, 0, 0),
    (2, 28, 16, 1, 28, 0, 0),
    (3, 44, 26, 1, 44, 0, 0),
    (4, 64, 18, 2, 32, 0, 0),
    (5, 86, 24, 2, 43, 0, 0),
    (6, 108, 16, 4, 27, 0, 0),
    (7, 124, 18, 4, 31, 0, 0),
    (8, 154, 22, 2, 38, 2, 39),
    (9, 182, 22, 3, 36, 2, 37),
    (10, 216, 26, 4, 43, 1, 44),
];

fn alignment_centers(version: u8) -> &'static [usize] {
    match version {
        1 => &[],
        2 => &[6, 18],
        3 => &[6, 22],
        4 => &[6, 26],
        5 => &[6, 30],
        6 => &[6, 34],
        7 => &[6, 22, 38],
        8 => &[6, 24, 42],
        9 => &[6, 26, 46],
        10 => &[6, 28, 50],
        _ => &[],
    }
}

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            r ^= a;
        }
        let hi = (a & 0x80) != 0;
        a <<= 1;
        if hi {
            a ^= 0x1D;
        }
        b >>= 1;
    }
    r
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
    let gen_poly = rs_generator(ec_len);
    let mut rem = vec![0u8; ec_len];
    for &b in data {
        let factor = b ^ rem[0];
        rem.copy_within(1.., 0);
        rem[ec_len - 1] = 0;
        for (idx, g) in gen_poly.iter().skip(1).enumerate() {
            rem[idx] ^= gf_mul(*g, factor);
        }
    }
    rem
}

fn encode_data_codewords(data: &[u8], version: u8, data_cap: usize) -> Vec<u8> {
    let mut bits: Vec<bool> = Vec::with_capacity(data_cap * 8);
    let push_bits = |buf: &mut Vec<bool>, val: usize, width: usize| {
        for shift in (0..width).rev() {
            buf.push(((val >> shift) & 1) != 0);
        }
    };
    push_bits(&mut bits, 0b0100, 4); // Byte mode
    let count_bits = if version <= 9 { 8 } else { 16 };
    push_bits(&mut bits, data.len(), count_bits);
    for &b in data {
        push_bits(&mut bits, b as usize, 8);
    }
    let max_bits = data_cap * 8;
    let term = (max_bits - bits.len()).min(4);
    for _ in 0..term {
        bits.push(false);
    }
    while bits.len() % 8 != 0 {
        bits.push(false);
    }
    let mut bytes = Vec::with_capacity(data_cap);
    for chunk in bits.chunks(8) {
        let mut byte = 0u8;
        for (i, &bit) in chunk.iter().enumerate() {
            if bit {
                byte |= 1 << (7 - i);
            }
        }
        bytes.push(byte);
    }
    let pad = [0xECu8, 0x11u8];
    let mut p_idx = 0usize;
    while bytes.len() < data_cap {
        bytes.push(pad[p_idx & 1]);
        p_idx += 1;
    }
    bytes
}

fn interleave_codewords(
    data_cw: &[u8],
    ec_per_block: usize,
    g1_blocks: usize,
    g1_dc: usize,
    g2_blocks: usize,
    g2_dc: usize,
) -> Vec<u8> {
    let mut blocks: Vec<&[u8]> = Vec::with_capacity(g1_blocks + g2_blocks);
    let mut eccs: Vec<Vec<u8>> = Vec::with_capacity(g1_blocks + g2_blocks);
    let mut off = 0usize;
    for _ in 0..g1_blocks {
        let blk = &data_cw[off..off + g1_dc];
        blocks.push(blk);
        eccs.push(rs_remainder(blk, ec_per_block));
        off += g1_dc;
    }
    for _ in 0..g2_blocks {
        let blk = &data_cw[off..off + g2_dc];
        blocks.push(blk);
        eccs.push(rs_remainder(blk, ec_per_block));
        off += g2_dc;
    }
    let max_dc = g1_dc.max(g2_dc);
    let mut out = Vec::with_capacity(data_cw.len() + ec_per_block * blocks.len());
    for col in 0..max_dc {
        for blk in &blocks {
            if let Some(&b) = blk.get(col) {
                out.push(b);
            }
        }
    }
    for col in 0..ec_per_block {
        for ec in &eccs {
            out.push(ec[col]);
        }
    }
    out
}

fn format_bits_level_m(mask: u8) -> u16 {
    let data = (mask as u16) & 0x07; // ECC Level M is 0b00
    let mut rem = data << 10;
    for shift in (10..=14).rev() {
        if (rem & (1 << shift)) != 0 {
            rem ^= 0x537 << (shift - 10);
        }
    }
    ((data << 10) | rem) ^ 0x5412
}

fn version_bits(version: u8) -> u32 {
    let d = version as u32;
    let mut rem = d << 12;
    for shift in (12..=17).rev() {
        if (rem & (1 << shift)) != 0 {
            rem ^= 0x1F25 << (shift - 12);
        }
    }
    (d << 12) | rem
}

struct Grid {
    n: usize,
    val: Vec<bool>,
    func: Vec<bool>,
}

impl Grid {
    fn new(n: usize) -> Self {
        Self {
            n,
            val: vec![false; n * n],
            func: vec![false; n * n],
        }
    }

    fn set_func(&mut self, x: usize, y: usize, v: bool) {
        let i = y * self.n + x;
        self.val[i] = v;
        self.func[i] = true;
    }

    fn draw_finder(&mut self, ox: usize, oy: usize) {
        for dy in -1isize..=7 {
            for dx in -1isize..=7 {
                let px = ox as isize + dx;
                let py = oy as isize + dy;
                if px < 0 || py < 0 || px >= self.n as isize || py >= self.n as isize {
                    continue;
                }
                let max_d = (dx - 3).abs().max((dy - 3).abs());
                let dark = max_d != 2 && max_d != 4;
                self.set_func(px as usize, py as usize, dark);
            }
        }
    }

    fn draw_alignment(&mut self, cx: usize, cy: usize) {
        for dy in -2isize..=2 {
            for dx in -2isize..=2 {
                let d = dx.abs().max(dy.abs());
                self.set_func(
                    (cx as isize + dx) as usize,
                    (cy as isize + dy) as usize,
                    d != 1,
                );
            }
        }
    }

    fn draw_function_patterns(&mut self, version: u8) {
        let n = self.n;
        self.draw_finder(0, 0);
        self.draw_finder(n - 7, 0);
        self.draw_finder(0, n - 7);
        for i in 8..(n - 8) {
            let dark = i % 2 == 0;
            self.set_func(i, 6, dark);
            self.set_func(6, i, dark);
        }
        let centers = alignment_centers(version);
        for &cy in centers {
            for &cx in centers {
                let overlaps =
                    (cx <= 8 && cy <= 8) || (cx <= 8 && cy >= n - 8) || (cx >= n - 8 && cy <= 8);
                if !overlaps {
                    self.draw_alignment(cx, cy);
                }
            }
        }
        self.set_func(8, n - 8, true); // Dark module
        // Reserve format areas
        for i in 0..9 {
            if i != 6 {
                self.set_func(8, i, false);
                self.set_func(i, 8, false);
            }
        }
        for i in 0..8 {
            self.set_func(n - 1 - i, 8, false);
            if i < 7 {
                self.set_func(8, n - 7 + i, false);
            }
        }
        if version >= 7 {
            let vb = version_bits(version);
            for k in 0..18 {
                let bit = ((vb >> k) & 1) != 0;
                let a = k / 3;
                let b = n - 11 + (k % 3);
                self.set_func(a, b, bit);
                self.set_func(b, a, bit);
            }
        }
    }

    fn place_codewords(&mut self, codewords: &[u8]) {
        let total_bits = codewords.len() * 8;
        let mut bit_idx = 0usize;
        let mut up = true;
        let mut col = self.n as isize - 1;
        while col >= 0 {
            if col == 6 {
                col -= 1;
            }
            for step in 0..self.n {
                let y = if up { self.n - 1 - step } else { step };
                for dx in 0..2 {
                    let x = (col - dx) as usize;
                    let i = y * self.n + x;
                    if !self.func[i] {
                        let bit = if bit_idx < total_bits {
                            let b = codewords[bit_idx >> 3];
                            ((b >> (7 - (bit_idx & 7))) & 1) != 0
                        } else {
                            false
                        };
                        self.val[i] = bit;
                        bit_idx += 1;
                    }
                }
            }
            up = !up;
            col -= 2;
        }
    }

    fn write_format_bits(&mut self, mask: u8) {
        let bits = format_bits_level_m(mask);
        let n = self.n;
        for i in 0..6 {
            let bit = ((bits >> i) & 1) != 0;
            self.set_func(8, i, bit);
        }
        self.set_func(8, 7, ((bits >> 6) & 1) != 0);
        self.set_func(8, 8, ((bits >> 7) & 1) != 0);
        self.set_func(7, 8, ((bits >> 8) & 1) != 0);
        for i in 9..15 {
            self.set_func(14 - i, 8, ((bits >> i) & 1) != 0);
        }
        for i in 0..8 {
            self.set_func(n - 1 - i, 8, ((bits >> i) & 1) != 0);
        }
        for i in 8..15 {
            self.set_func(8, n - 15 + i, ((bits >> i) & 1) != 0);
        }
    }
}

fn mask_bit(mask: u8, x: usize, y: usize) -> bool {
    match mask {
        0 => (x + y) % 2 == 0,
        1 => y % 2 == 0,
        2 => x % 3 == 0,
        3 => (x + y) % 3 == 0,
        4 => ((y / 2) + (x / 3)) % 2 == 0,
        5 => ((x * y) % 2 + (x * y) % 3) == 0,
        6 => (((x * y) % 2 + (x * y) % 3) % 2) == 0,
        _ => (((x + y) % 2 + (x * y) % 3) % 2) == 0,
    }
}

fn penalty_score(n: usize, val: &[bool]) -> u32 {
    let mut score = 0u32;
    for y in 0..n {
        let mut run_col = 1u32;
        let mut run_row = 1u32;
        for x in 1..n {
            if val[y * n + x] == val[y * n + x - 1] {
                run_row += 1;
                if run_row == 5 {
                    score += 3;
                } else if run_row > 5 {
                    score += 1;
                }
            } else {
                run_row = 1;
            }
            if val[x * n + y] == val[(x - 1) * n + y] {
                run_col += 1;
                if run_col == 5 {
                    score += 3;
                } else if run_col > 5 {
                    score += 1;
                }
            } else {
                run_col = 1;
            }
        }
    }
    for y in 0..(n - 1) {
        for x in 0..(n - 1) {
            let c = val[y * n + x];
            if val[y * n + x + 1] == c && val[(y + 1) * n + x] == c && val[(y + 1) * n + x + 1] == c
            {
                score += 3;
            }
        }
    }
    let dark = val.iter().filter(|&&b| b).count() as i32;
    let total = (n * n) as i32;
    let diff = ((dark * 100 / total) - 50).abs() / 5;
    score + (diff as u32) * 10
}

impl QrMatrix {
    pub fn encode_bytes(data: &[u8]) -> Result<Self, &'static str> {
        let spec = VERSION_M_SPECS
            .iter()
            .find(|&&(v, cap, ..)| {
                let overhead_bytes = if v <= 9 { 2 } else { 3 };
                data.len() + overhead_bytes <= cap
            })
            .copied()
            .ok_or("Dữ liệu mã QR vượt quá dung lượng Version 10 Level M.")?;

        let (version, data_cap, ec_per_block, g1_blocks, g1_dc, g2_blocks, g2_dc) = spec;
        let size = 17 + 4 * (version as usize);
        let data_cw = encode_data_codewords(data, version, data_cap);
        let full_cw =
            interleave_codewords(&data_cw, ec_per_block, g1_blocks, g1_dc, g2_blocks, g2_dc);

        let mut base = Grid::new(size);
        base.draw_function_patterns(version);
        base.place_codewords(&full_cw);

        let mut best_mask = 0u8;
        let mut best_score = u32::MAX;
        let mut best_modules = Vec::new();
        for mask in 0..8u8 {
            let mut candidate = Grid {
                n: size,
                val: base.val.clone(),
                func: base.func.clone(),
            };
            for y in 0..size {
                for x in 0..size {
                    let i = y * size + x;
                    if !candidate.func[i] && mask_bit(mask, x, y) {
                        candidate.val[i] = !candidate.val[i];
                    }
                }
            }
            candidate.write_format_bits(mask);
            let s = penalty_score(size, &candidate.val);
            if s < best_score {
                best_score = s;
                best_mask = mask;
                best_modules = candidate.val;
            }
        }
        let _ = best_mask;
        Ok(Self {
            version,
            size,
            modules: best_modules,
        })
    }
}
