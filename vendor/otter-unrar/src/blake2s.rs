// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Port de `blake2s.cpp` y `blake2sp.cpp` (UnRAR 7.2.4).
// Basado en código de dominio público de Samuel Neves (2012).

pub const BLAKE2S_BLOCKBYTES: usize = 64;
pub const BLAKE2S_OUTBYTES: usize = 32;
pub const PARALLELISM_DEGREE: usize = 8;

const SIGMA: [[usize; 16]; 10] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
    [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
    [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
    [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
    [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
    [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
    [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
    [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
];

const IV: [u32; 8] = [
    0x6A09_E667,
    0xBB67_AE85,
    0x3C6E_F372,
    0xA54F_F53A,
    0x510E_527F,
    0x9B05_688C,
    0x1F83_D9AB,
    0x5BE0_CD19,
];

#[derive(Clone)]
struct Blake2sState {
    h: [u32; 8],
    t: [u32; 2],
    f: [u32; 2],
    buf: [u8; 2 * BLAKE2S_BLOCKBYTES],
    buflen: usize,
    last_node: bool,
}

impl Blake2sState {
    fn new_param(node_offset: u32, node_depth: u32) -> Self {
        let mut h = IV;
        h[0] ^= 0x0208_0020; // Parámetros BLAKE2sp (fanout=8, maxdepth=2, digest_len=32)
        h[2] ^= node_offset;
        h[3] ^= (node_depth << 16) | 0x2000_0000;
        Self {
            h,
            t: [0; 2],
            f: [0; 2],
            buf: [0; 2 * BLAKE2S_BLOCKBYTES],
            buflen: 0,
            last_node: false,
        }
    }

    #[inline]
    fn increment_counter(&mut self, inc: u32) {
        let (next, overflow) = self.t[0].overflowing_add(inc);
        self.t[0] = next;
        if overflow {
            self.t[1] = self.t[1].wrapping_add(1);
        }
    }

    #[inline]
    fn set_lastblock(&mut self) {
        if self.last_node {
            self.f[1] = u32::MAX;
        }
        self.f[0] = u32::MAX;
    }

    fn compress(&mut self, block: &[u8]) {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            let off = i * 4;
            *word =
                u32::from_le_bytes([block[off], block[off + 1], block[off + 2], block[off + 3]]);
        }

        let mut v = [0u32; 16];
        v[..8].copy_from_slice(&self.h);
        v[8] = IV[0];
        v[9] = IV[1];
        v[10] = IV[2];
        v[11] = IV[3];
        v[12] = self.t[0] ^ IV[4];
        v[13] = self.t[1] ^ IV[5];
        v[14] = self.f[0] ^ IV[6];
        v[15] = self.f[1] ^ IV[7];

        #[inline(always)]
        fn g(
            m: &[u32; 16],
            s: &[usize; 16],
            i: usize,
            v: &mut [u32; 16],
            a: usize,
            b: usize,
            c: usize,
            d: usize,
        ) {
            v[a] = v[a].wrapping_add(v[b]).wrapping_add(m[s[2 * i]]);
            v[d] = (v[d] ^ v[a]).rotate_right(16);
            v[c] = v[c].wrapping_add(v[d]);
            v[b] = (v[b] ^ v[c]).rotate_right(12);
            v[a] = v[a].wrapping_add(v[b]).wrapping_add(m[s[2 * i + 1]]);
            v[d] = (v[d] ^ v[a]).rotate_right(8);
            v[c] = v[c].wrapping_add(v[d]);
            v[b] = (v[b] ^ v[c]).rotate_right(7);
        }

        for s in &SIGMA {
            g(&m, s, 0, &mut v, 0, 4, 8, 12);
            g(&m, s, 1, &mut v, 1, 5, 9, 13);
            g(&m, s, 2, &mut v, 2, 6, 10, 14);
            g(&m, s, 3, &mut v, 3, 7, 11, 15);
            g(&m, s, 4, &mut v, 0, 5, 10, 15);
            g(&m, s, 5, &mut v, 1, 6, 11, 12);
            g(&m, s, 6, &mut v, 2, 7, 8, 13);
            g(&m, s, 7, &mut v, 3, 4, 9, 14);
        }

        for i in 0..8 {
            self.h[i] ^= v[i] ^ v[i + 8];
        }
    }

    fn update(&mut self, mut input: &[u8]) {
        while !input.is_empty() {
            let left = self.buflen;
            let fill = 2 * BLAKE2S_BLOCKBYTES - left;
            if input.len() > fill {
                self.buf[left..left + fill].copy_from_slice(&input[..fill]);
                self.buflen += fill;
                self.increment_counter(BLAKE2S_BLOCKBYTES as u32);
                let block = {
                    let mut b = [0u8; BLAKE2S_BLOCKBYTES];
                    b.copy_from_slice(&self.buf[..BLAKE2S_BLOCKBYTES]);
                    b
                };
                self.compress(&block);
                self.buf
                    .copy_within(BLAKE2S_BLOCKBYTES..2 * BLAKE2S_BLOCKBYTES, 0);
                self.buflen -= BLAKE2S_BLOCKBYTES;
                input = &input[fill..];
            } else {
                self.buf[left..left + input.len()].copy_from_slice(input);
                self.buflen += input.len();
                break;
            }
        }
    }

    fn finalize(mut self) -> [u8; BLAKE2S_OUTBYTES] {
        if self.buflen > BLAKE2S_BLOCKBYTES {
            self.increment_counter(BLAKE2S_BLOCKBYTES as u32);
            let block = {
                let mut b = [0u8; BLAKE2S_BLOCKBYTES];
                b.copy_from_slice(&self.buf[..BLAKE2S_BLOCKBYTES]);
                b
            };
            self.compress(&block);
            self.buflen -= BLAKE2S_BLOCKBYTES;
            self.buf
                .copy_within(BLAKE2S_BLOCKBYTES..BLAKE2S_BLOCKBYTES + self.buflen, 0);
        }
        self.increment_counter(self.buflen as u32);
        self.set_lastblock();
        self.buf[self.buflen..].fill(0);
        let block = {
            let mut b = [0u8; BLAKE2S_BLOCKBYTES];
            b.copy_from_slice(&self.buf[..BLAKE2S_BLOCKBYTES]);
            b
        };
        self.compress(&block);
        let mut out = [0u8; BLAKE2S_OUTBYTES];
        for i in 0..8 {
            out[i * 4..i * 4 + 4].copy_from_slice(&self.h[i].to_le_bytes());
        }
        out
    }
}

#[cfg(not(feature = "accelerated"))]
pub struct Blake2sp {
    root: Blake2sState,
    leaves: [Blake2sState; PARALLELISM_DEGREE],
    buf: [u8; PARALLELISM_DEGREE * BLAKE2S_BLOCKBYTES],
    buflen: usize,
}

#[cfg(not(feature = "accelerated"))]
impl Default for Blake2sp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(feature = "accelerated"))]
impl Blake2sp {
    pub fn new() -> Self {
        let mut root = Blake2sState::new_param(0, 1);
        root.last_node = true;
        let mut leaves = std::array::from_fn(|i| Blake2sState::new_param(i as u32, 0));
        leaves[PARALLELISM_DEGREE - 1].last_node = true;
        Self {
            root,
            leaves,
            buf: [0; PARALLELISM_DEGREE * BLAKE2S_BLOCKBYTES],
            buflen: 0,
        }
    }

    pub fn update(&mut self, mut input: &[u8]) {
        const STRIDE: usize = PARALLELISM_DEGREE * BLAKE2S_BLOCKBYTES;
        let mut left = self.buflen;
        let fill = STRIDE - left;

        if left > 0 && input.len() >= fill {
            self.buf[left..STRIDE].copy_from_slice(&input[..fill]);
            for i in 0..PARALLELISM_DEGREE {
                let start = i * BLAKE2S_BLOCKBYTES;
                self.leaves[i].update(&self.buf[start..start + BLAKE2S_BLOCKBYTES]);
            }
            input = &input[fill..];
            left = 0;
        }

        while input.len() >= STRIDE {
            let chunk = &input[..STRIDE];
            for i in 0..PARALLELISM_DEGREE {
                let start = i * BLAKE2S_BLOCKBYTES;
                self.leaves[i].update(&chunk[start..start + BLAKE2S_BLOCKBYTES]);
            }
            input = &input[STRIDE..];
        }

        if !input.is_empty() {
            self.buf[left..left + input.len()].copy_from_slice(input);
        }
        self.buflen = left + input.len();
    }

    pub fn finalize(mut self) -> [u8; BLAKE2S_OUTBYTES] {
        for i in 0..PARALLELISM_DEGREE {
            let start = i * BLAKE2S_BLOCKBYTES;
            if self.buflen > start {
                let left = (self.buflen - start).min(BLAKE2S_BLOCKBYTES);
                self.leaves[i].update(&self.buf[start..start + left]);
            }
            let leaf = std::mem::replace(&mut self.leaves[i], Blake2sState::new_param(i as u32, 0));
            let digest = leaf.finalize();
            self.root.update(&digest);
        }
        self.root.finalize()
    }
}

#[cfg(feature = "accelerated")]
pub struct Blake2sp(blake2s_simd::blake2sp::State);

#[cfg(feature = "accelerated")]
impl Blake2sp {
    pub fn new() -> Self {
        Self(blake2s_simd::blake2sp::State::new())
    }
    pub fn update(&mut self, input: &[u8]) {
        self.0.update(input);
    }
    pub fn finalize(self) -> [u8; 32] {
        *self.0.finalize().as_array()
    }
}

pub fn blake2sp(data: &[u8]) -> [u8; BLAKE2S_OUTBYTES] {
    let mut h = Blake2sp::new();
    h.update(data);
    h.finalize()
}

/// Versión paralela de BLAKE2sp (8 hojas repartidas en 4 hilos con `std::thread::scope`).
/// Produce exactamente el mismo digest que `blake2sp()`.
pub fn blake2sp_parallel(data: &[u8]) -> [u8; BLAKE2S_OUTBYTES] {
    const STRIDE: usize = PARALLELISM_DEGREE * BLAKE2S_BLOCKBYTES;
    if data.len() < 1024 * 1024 {
        return blake2sp(data);
    }
    let full_len = data.len() - (data.len() % STRIDE);
    let full = &data[..full_len];
    let tail = &data[full_len..];

    // Cada hilo conserva dos hojas privadas para evitar compartir líneas de caché.
    // El último bloque se reserva para aplicar las marcas de finalización.
    let leaves = std::thread::scope(|scope| {
        let workers: [_; 4] = std::array::from_fn(|group| {
            scope.spawn(move || {
                let mut pair: [_; 2] =
                    std::array::from_fn(|j| Blake2sState::new_param((group * 2 + j) as u32, 0));
                for stripe in full[..full_len - STRIDE].chunks_exact(STRIDE) {
                    for (j, leaf) in pair.iter_mut().enumerate() {
                        let start = (group * 2 + j) * BLAKE2S_BLOCKBYTES;
                        leaf.increment_counter(BLAKE2S_BLOCKBYTES as u32);
                        leaf.compress(&stripe[start..start + BLAKE2S_BLOCKBYTES]);
                    }
                }
                pair
            })
        });
        workers.map(|h| h.join().unwrap())
    });

    let mut root = Blake2sState::new_param(0, 1);
    root.last_node = true;
    for (i, mut leaf) in leaves.into_iter().flatten().enumerate() {
        let start = i * BLAKE2S_BLOCKBYTES;
        leaf.last_node = i == PARALLELISM_DEGREE - 1;
        let end = full_len - STRIDE + start;
        leaf.update(&full[end..end + BLAKE2S_BLOCKBYTES]);
        if tail.len() > start {
            let left = (tail.len() - start).min(BLAKE2S_BLOCKBYTES);
            leaf.update(&tail[start..start + left]);
        }
        let digest = leaf.finalize();
        root.update(&digest);
    }
    root.finalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blake2sp_empty_vector() {
        // Vector oficial de especificación BLAKE2sp para entrada vacía.
        let digest = blake2sp(b"");
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "dd0e891776933f43c7d032b08a917e25741f8aa9a12c12e1cac8801500f2ca4f"
        );
    }

    #[test]
    fn blake2sp_parallel_matches_serial() {
        let data: Vec<u8> = (0usize..(2 * 1024 * 1024 + 333))
            .map(|i| (i.wrapping_mul(31) ^ (i >> 3)) as u8)
            .collect();
        assert_eq!(blake2sp(&data), blake2sp_parallel(&data));
    }
}
