// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Port seguro (cero `unsafe`) de `coder.hpp`, `coder.cpp`, `suballoc.hpp`,
// `suballoc.cpp`, `model.hpp` y `model.cpp` (UnRAR 7.2.4 / PPMd de Dmitry Shkarin).
// Usa un heap plano `Vec<u8>` con offsets `u32` y `UNIT_SIZE = 12`, fiel al formato original.

use crate::bit_input::BitInput;

const MAX_O: usize = 64;
const TOP: u32 = 1 << 24;
const BOT: u32 = 1 << 15;

const INT_BITS: u32 = 7;
const PERIOD_BITS: u32 = 7;
const TOT_BITS: u32 = INT_BITS + PERIOD_BITS;
const INTERVAL: u16 = 1 << INT_BITS;
const BIN_SCALE: u16 = 1 << TOT_BITS;
const MAX_FREQ: u8 = 124;

const N1: usize = 4;
const N2: usize = 4;
const N3: usize = 4;
const N4: usize = (128 + 3 - 1 * N1 - 2 * N2 - 3 * N3) / 4;
const N_INDEXES: usize = N1 + N2 + N3 + N4;
const UNIT_SIZE: usize = 12;
const NULL_OFF: u32 = 0;

const EXP_ESCAPE: [u8; 16] = [25, 14, 9, 7, 5, 5, 4, 4, 4, 3, 3, 3, 2, 2, 2, 2];
const INIT_BIN_ESC: [u16; 8] = [
    0x3CDD, 0x1F3F, 0x59BF, 0x48F3, 0x64A1, 0x5ABC, 0x6632, 0x6051,
];

#[inline]
fn get_mean(summ: u16, shift: u32, round: u32) -> u16 {
    (summ.wrapping_add(1u16 << (shift - round))) >> shift
}

#[derive(Clone, Copy, Default)]
struct State {
    symbol: u8,
    freq: u8,
    successor: u32,
}

#[derive(Clone, Copy, Default)]
struct See2Context {
    summ: u16,
    shift: u8,
    count: u8,
}

impl See2Context {
    fn init(&mut self, init_val: u16) {
        self.shift = (PERIOD_BITS - 4) as u8;
        self.summ = init_val << self.shift;
        self.count = 4;
    }

    fn get_mean(&mut self) -> u32 {
        let ret_val = ((self.summ as i16) >> self.shift) as i32;
        self.summ = self.summ.wrapping_sub(ret_val as u16);
        (ret_val + i32::from(ret_val == 0)) as u32
    }

    fn update(&mut self) {
        if (self.shift as u32) < PERIOD_BITS {
            self.count = self.count.wrapping_sub(1);
            if self.count == 0 {
                self.summ = self.summ.wrapping_add(self.summ);
                self.count = 3u8 << self.shift;
                self.shift += 1;
            }
        }
    }
}

struct RangeCoder {
    low: u32,
    code: u32,
    range: u32,
    low_count: u32,
    high_count: u32,
    scale: u32,
}

impl Default for RangeCoder {
    fn default() -> Self {
        Self {
            low: 0,
            code: 0,
            range: u32::MAX,
            low_count: 0,
            high_count: 0,
            scale: 1,
        }
    }
}

#[inline]
fn get_char(inp: &mut BitInput<'_>) -> u8 {
    let ch = inp.byte_at(inp.in_addr);
    inp.addbits(8);
    ch
}

impl RangeCoder {
    fn init_decoder(&mut self, inp: &mut BitInput<'_>) {
        self.low = 0;
        self.code = 0;
        self.range = u32::MAX;
        for _ in 0..4 {
            self.code = (self.code << 8) | (get_char(inp) as u32);
        }
    }

    #[inline]
    fn get_current_count(&mut self) -> u32 {
        if self.scale == 0 {
            return u32::MAX;
        }
        self.range /= self.scale;
        if self.range == 0 {
            return u32::MAX;
        }
        self.code.wrapping_sub(self.low) / self.range
    }

    #[inline]
    fn get_current_shift_count(&mut self, shift: u32) -> u32 {
        self.range >>= shift;
        if self.range == 0 {
            return u32::MAX;
        }
        self.code.wrapping_sub(self.low) / self.range
    }

    #[inline]
    fn decode(&mut self) {
        self.low = self
            .low
            .wrapping_add(self.range.wrapping_mul(self.low_count));
        self.range = self
            .range
            .wrapping_mul(self.high_count.wrapping_sub(self.low_count));
    }

    #[inline]
    fn normalize(&mut self, inp: &mut BitInput<'_>) {
        while (self.low ^ (self.low.wrapping_add(self.range))) < TOP
            || (self.range < BOT && {
                self.range = (0u32.wrapping_sub(self.low)) & (BOT - 1);
                true
            })
        {
            self.code = (self.code << 8) | (get_char(inp) as u32);
            self.range <<= 8;
            self.low <<= 8;
        }
    }
}

struct SubAllocator {
    heap: Vec<u8>,
    sub_allocator_size: usize,
    p_text: u32,
    units_start: u32,
    lo_unit: u32,
    hi_unit: u32,
    free_list: [u32; N_INDEXES],
    indx2units: [u8; N_INDEXES],
    units2indx: [u8; 128],
    glue_count: u8,
}

impl Default for SubAllocator {
    fn default() -> Self {
        Self {
            heap: Vec::new(),
            sub_allocator_size: 0,
            p_text: UNIT_SIZE as u32,
            units_start: UNIT_SIZE as u32,
            lo_unit: UNIT_SIZE as u32,
            hi_unit: UNIT_SIZE as u32,
            free_list: [NULL_OFF; N_INDEXES],
            indx2units: [0; N_INDEXES],
            units2indx: [0; 128],
            glue_count: 0,
        }
    }
}

impl SubAllocator {
    #[inline]
    fn r_u16(&self, off: u32) -> u16 {
        let i = off as usize;
        u16::from_le_bytes([self.heap[i], self.heap[i + 1]])
    }

    #[inline]
    fn w_u16(&mut self, off: u32, val: u16) {
        let i = off as usize;
        let b = val.to_le_bytes();
        self.heap[i] = b[0];
        self.heap[i + 1] = b[1];
    }

    #[inline]
    fn r_u32(&self, off: u32) -> u32 {
        let i = off as usize;
        u32::from_le_bytes([
            self.heap[i],
            self.heap[i + 1],
            self.heap[i + 2],
            self.heap[i + 3],
        ])
    }

    #[inline]
    fn w_u32(&mut self, off: u32, val: u32) {
        let i = off as usize;
        let b = val.to_le_bytes();
        self.heap[i..i + 4].copy_from_slice(&b);
    }

    #[inline]
    fn u2b(nu: usize) -> u32 {
        (UNIT_SIZE * nu) as u32
    }

    fn stop(&mut self) {
        self.sub_allocator_size = 0;
        self.heap.clear();
    }

    fn start(&mut self, sa_size_mb: usize) {
        let t = sa_size_mb.max(1) << 20;
        if self.sub_allocator_size == t {
            return;
        }
        self.stop();
        // Reservamos UNIT_SIZE bytes en offset 0 como centinela NULL_OFF.
        let alloc = t + 2 * UNIT_SIZE;
        self.heap = vec![0u8; alloc];
        self.sub_allocator_size = t;
    }

    fn init(&mut self) {
        self.free_list.fill(NULL_OFF);
        let base = UNIT_SIZE as u32;
        self.p_text = base;
        let size2 = UNIT_SIZE * (self.sub_allocator_size / 8 / UNIT_SIZE * 7);
        let size1 = self.sub_allocator_size - size2;
        let aligned_size1 = (size1 / UNIT_SIZE) * UNIT_SIZE;
        self.units_start = base + aligned_size1 as u32;
        self.lo_unit = self.units_start;
        self.hi_unit = self.lo_unit + size2 as u32;

        let mut i = 0usize;
        let mut k = 1usize;
        while i < N1 {
            self.indx2units[i] = k as u8;
            i += 1;
            k += 1;
        }
        k += 1;
        while i < N1 + N2 {
            self.indx2units[i] = k as u8;
            i += 1;
            k += 2;
        }
        k += 1;
        while i < N1 + N2 + N3 {
            self.indx2units[i] = k as u8;
            i += 1;
            k += 3;
        }
        k += 1;
        while i < N1 + N2 + N3 + N4 {
            self.indx2units[i] = k as u8;
            i += 1;
            k += 4;
        }
        self.glue_count = 0;
        let mut idx = 0usize;
        for u in 0..128usize {
            if (self.indx2units[idx] as usize) < u + 1 {
                idx += 1;
            }
            self.units2indx[u] = idx as u8;
        }
    }

    #[inline]
    fn insert_node(&mut self, p: u32, indx: usize) {
        let next = self.free_list[indx];
        self.w_u32(p, next);
        self.free_list[indx] = p;
    }

    #[inline]
    fn remove_node(&mut self, indx: usize) -> u32 {
        let ret = self.free_list[indx];
        self.free_list[indx] = self.r_u32(ret);
        ret
    }

    fn split_block(&mut self, pv: u32, old_indx: usize, new_indx: usize) {
        let mut u_diff =
            (self.indx2units[old_indx] as usize) - (self.indx2units[new_indx] as usize);
        let mut p = pv + Self::u2b(self.indx2units[new_indx] as usize);
        let mut i = self.units2indx[u_diff - 1] as usize;
        if (self.indx2units[i] as usize) != u_diff {
            i -= 1;
            self.insert_node(p, i);
            let step = self.indx2units[i] as usize;
            p += Self::u2b(step);
            u_diff -= step;
        }
        self.insert_node(p, self.units2indx[u_diff - 1] as usize);
    }

    fn mb_insert_at(&mut self, node: u32, prev: u32) {
        let next = self.r_u32(prev + 4);
        self.w_u32(node + 8, prev);
        self.w_u32(node + 4, next);
        self.w_u32(next + 8, node);
        self.w_u32(prev + 4, node);
    }

    fn mb_remove(&mut self, node: u32) {
        let next = self.r_u32(node + 4);
        let prev = self.r_u32(node + 8);
        self.w_u32(next + 8, prev);
        self.w_u32(prev + 4, next);
    }

    fn glue_free_blocks(&mut self) {
        let s0 = self.heap.len() as u32 - UNIT_SIZE as u32;
        if self.lo_unit != self.hi_unit {
            self.heap[self.lo_unit as usize] = 0;
        }
        self.w_u32(s0 + 4, s0);
        self.w_u32(s0 + 8, s0);
        for i in 0..N_INDEXES {
            while self.free_list[i] != NULL_OFF {
                let p = self.remove_node(i);
                self.mb_insert_at(p, s0);
                self.w_u16(p, 0xFFFF);
                self.w_u16(p + 2, self.indx2units[i] as u16);
            }
        }
        let mut p = self.r_u32(s0 + 4);
        while p != s0 {
            let mut nu = self.r_u16(p + 2) as usize;
            loop {
                let p1 = p + Self::u2b(nu);
                if (p1 as usize) + UNIT_SIZE > self.heap.len() {
                    break;
                }
                if self.r_u16(p1) == 0xFFFF {
                    let p1_nu = self.r_u16(p1 + 2) as usize;
                    if nu + p1_nu < 0x10000 {
                        self.mb_remove(p1);
                        nu += p1_nu;
                        self.w_u16(p + 2, nu as u16);
                        continue;
                    }
                }
                break;
            }
            p = self.r_u32(p + 4);
        }
        loop {
            let mut p = self.r_u32(s0 + 4);
            if p == s0 {
                break;
            }
            self.mb_remove(p);
            let mut sz = self.r_u16(p + 2) as usize;
            while sz > 128 {
                self.insert_node(p, N_INDEXES - 1);
                sz -= 128;
                p += Self::u2b(128);
            }
            let mut i = self.units2indx[sz - 1] as usize;
            if (self.indx2units[i] as usize) != sz {
                i -= 1;
                let k = sz - (self.indx2units[i] as usize);
                self.insert_node(p + Self::u2b(sz - k), k - 1);
            }
            self.insert_node(p, i);
        }
    }

    fn alloc_units_rare(&mut self, indx: usize) -> u32 {
        if self.glue_count == 0 {
            self.glue_count = 255;
            self.glue_free_blocks();
            if self.free_list[indx] != NULL_OFF {
                return self.remove_node(indx);
            }
        }
        let mut i = indx;
        loop {
            i += 1;
            if i == N_INDEXES {
                self.glue_count = self.glue_count.wrapping_sub(1);
                let bytes = Self::u2b(self.indx2units[indx] as usize);
                if self.units_start.saturating_sub(self.p_text) > bytes {
                    self.units_start -= bytes;
                    return self.units_start;
                }
                return NULL_OFF;
            }
            if self.free_list[i] != NULL_OFF {
                let ret = self.remove_node(i);
                self.split_block(ret, i, indx);
                return ret;
            }
        }
    }

    fn alloc_units(&mut self, nu: usize) -> u32 {
        let indx = self.units2indx[nu - 1] as usize;
        if self.free_list[indx] != NULL_OFF {
            return self.remove_node(indx);
        }
        let ret = self.lo_unit;
        let bytes = Self::u2b(self.indx2units[indx] as usize);
        if ret + bytes <= self.hi_unit {
            self.lo_unit = ret + bytes;
            return ret;
        }
        self.alloc_units_rare(indx)
    }

    fn alloc_context(&mut self) -> u32 {
        if self.hi_unit != self.lo_unit {
            self.hi_unit -= UNIT_SIZE as u32;
            return self.hi_unit;
        }
        if self.free_list[0] != NULL_OFF {
            return self.remove_node(0);
        }
        self.alloc_units_rare(0)
    }

    fn expand_units(&mut self, old_ptr: u32, old_nu: usize) -> u32 {
        let i0 = self.units2indx[old_nu - 1] as usize;
        let i1 = self.units2indx[old_nu] as usize;
        if i0 == i1 {
            return old_ptr;
        }
        let ptr = self.alloc_units(old_nu + 1);
        if ptr != NULL_OFF {
            let n = Self::u2b(old_nu) as usize;
            let src = old_ptr as usize;
            let dst = ptr as usize;
            self.heap.copy_within(src..src + n, dst);
            self.insert_node(old_ptr, i0);
        }
        ptr
    }

    fn shrink_units(&mut self, old_ptr: u32, old_nu: usize, new_nu: usize) -> u32 {
        let i0 = self.units2indx[old_nu - 1] as usize;
        let i1 = self.units2indx[new_nu - 1] as usize;
        if i0 == i1 {
            return old_ptr;
        }
        if self.free_list[i1] != NULL_OFF {
            let ptr = self.remove_node(i1);
            let n = Self::u2b(new_nu) as usize;
            let src = old_ptr as usize;
            let dst = ptr as usize;
            self.heap.copy_within(src..src + n, dst);
            self.insert_node(old_ptr, i0);
            ptr
        } else {
            self.split_block(old_ptr, i0, i1);
            old_ptr
        }
    }

    fn free_units(&mut self, ptr: u32, old_nu: usize) {
        let indx = self.units2indx[old_nu - 1] as usize;
        self.insert_node(ptr, indx);
    }

    #[inline]
    fn valid_ptr(&self, ptr: u32) -> bool {
        ptr > self.p_text && (ptr as usize) + UNIT_SIZE <= self.heap.len()
    }
}

pub struct ModelPpm {
    see2_cont: [[See2Context; 16]; 25],
    dummy_see2: See2Context,
    min_ctx: u32,
    max_ctx: u32,
    found_state: u32,
    num_masked: i32,
    init_esc: i32,
    order_fall: i32,
    max_order: i32,
    run_length: i32,
    init_rl: i32,
    unmasked: [u32; 256],
    char_mask: [u8; 256],
    ns2indx: [u8; 256],
    ns2bs_indx: [u8; 256],
    hb2flag: [u8; 256],
    esc_count: u8,
    prev_success: u8,
    hi_bits_flag: u8,
    bin_summ: [[u16; 64]; 128],
    coder: RangeCoder,
    sa: SubAllocator,
}

impl Default for ModelPpm {
    fn default() -> Self {
        Self {
            see2_cont: [[See2Context::default(); 16]; 25],
            dummy_see2: See2Context::default(),
            min_ctx: NULL_OFF,
            max_ctx: NULL_OFF,
            found_state: NULL_OFF,
            num_masked: 0,
            init_esc: 0,
            order_fall: 0,
            max_order: 0,
            run_length: 0,
            init_rl: 0,
            unmasked: [0; 256],
            char_mask: [0; 256],
            ns2indx: [0; 256],
            ns2bs_indx: [0; 256],
            hb2flag: [0; 256],
            esc_count: 1,
            prev_success: 0,
            hi_bits_flag: 0,
            bin_summ: [[0; 64]; 128],
            coder: RangeCoder::default(),
            sa: SubAllocator::default(),
        }
    }
}

impl ModelPpm {
    #[inline]
    fn ctx_num_stats(&self, ctx: u32) -> u16 {
        self.sa.r_u16(ctx)
    }
    #[inline]
    fn set_ctx_num_stats(&mut self, ctx: u32, v: u16) {
        self.sa.w_u16(ctx, v);
    }
    #[inline]
    fn ctx_summ_freq(&self, ctx: u32) -> u16 {
        self.sa.r_u16(ctx + 2)
    }
    #[inline]
    fn set_ctx_summ_freq(&mut self, ctx: u32, v: u16) {
        self.sa.w_u16(ctx + 2, v);
    }
    #[inline]
    fn ctx_stats(&self, ctx: u32) -> u32 {
        self.sa.r_u32(ctx + 4)
    }
    #[inline]
    fn set_ctx_stats(&mut self, ctx: u32, v: u32) {
        self.sa.w_u32(ctx + 4, v);
    }
    #[inline]
    fn ctx_suffix(&self, ctx: u32) -> u32 {
        self.sa.r_u32(ctx + 8)
    }
    #[inline]
    fn set_ctx_suffix(&mut self, ctx: u32, v: u32) {
        self.sa.w_u32(ctx + 8, v);
    }
    #[inline]
    fn ctx_one_state(&self, ctx: u32) -> u32 {
        ctx + 2
    }
    #[inline]
    fn r_state(&self, p: u32) -> State {
        let i = p as usize;
        State {
            symbol: self.sa.heap[i],
            freq: self.sa.heap[i + 1],
            successor: u32::from_le_bytes([
                self.sa.heap[i + 2],
                self.sa.heap[i + 3],
                self.sa.heap[i + 4],
                self.sa.heap[i + 5],
            ]),
        }
    }
    #[inline]
    fn w_state(&mut self, p: u32, s: State) {
        let i = p as usize;
        self.sa.heap[i] = s.symbol;
        self.sa.heap[i + 1] = s.freq;
        self.sa.heap[i + 2..i + 6].copy_from_slice(&s.successor.to_le_bytes());
    }
    #[inline]
    fn swap_states(&mut self, a: u32, b: u32) {
        let sa = self.r_state(a);
        let sb = self.r_state(b);
        self.w_state(a, sb);
        self.w_state(b, sa);
    }

    fn create_child(&mut self, parent: u32, p_stats: u32, first: State) -> u32 {
        let pc = self.sa.alloc_context();
        if pc != NULL_OFF {
            self.set_ctx_num_stats(pc, 1);
            let os = self.ctx_one_state(pc);
            self.w_state(os, first);
            self.set_ctx_suffix(pc, parent);
            let mut ps = self.r_state(p_stats);
            ps.successor = pc;
            self.w_state(p_stats, ps);
        }
        pc
    }

    fn restart_model_rare(&mut self) -> bool {
        self.char_mask.fill(0);
        self.sa.init();
        self.init_rl = -(self.max_order.min(12)) - 1;
        let root = self.sa.alloc_context();
        if root == NULL_OFF {
            return false;
        }
        self.min_ctx = root;
        self.max_ctx = root;
        self.set_ctx_suffix(root, NULL_OFF);
        self.order_fall = self.max_order;
        self.set_ctx_num_stats(root, 256);
        self.set_ctx_summ_freq(root, 257);
        let stats = self.sa.alloc_units(256 / 2);
        if stats == NULL_OFF {
            return false;
        }
        self.set_ctx_stats(root, stats);
        self.found_state = stats;
        self.run_length = self.init_rl;
        self.prev_success = 0;
        for i in 0..256u32 {
            self.w_state(
                stats + i * 6,
                State {
                    symbol: i as u8,
                    freq: 1,
                    successor: NULL_OFF,
                },
            );
        }
        for i in 0..128usize {
            for k in 0..8usize {
                for m in (0..64usize).step_by(8) {
                    self.bin_summ[i][k + m] = BIN_SCALE - INIT_BIN_ESC[k] / ((i + 2) as u16);
                }
            }
        }
        for i in 0..25usize {
            for k in 0..16usize {
                self.see2_cont[i][k].init((5 * i + 10) as u16);
            }
        }
        true
    }

    fn start_model_rare(&mut self, max_order: i32) -> bool {
        self.esc_count = 1;
        self.max_order = max_order;
        if !self.restart_model_rare() {
            return false;
        }
        self.ns2bs_indx[0] = 0;
        self.ns2bs_indx[1] = 2;
        self.ns2bs_indx[2..11].fill(4);
        self.ns2bs_indx[11..256].fill(6);
        for i in 0..3usize {
            self.ns2indx[i] = i as u8;
        }
        let mut m = 3u8;
        let mut k = 1usize;
        let mut step = 1usize;
        for i in 3..256usize {
            self.ns2indx[i] = m;
            k -= 1;
            if k == 0 {
                step += 1;
                k = step;
                m += 1;
            }
        }
        self.hb2flag[..0x40].fill(0);
        self.hb2flag[0x40..].fill(0x08);
        self.dummy_see2.shift = PERIOD_BITS as u8;
        true
    }

    fn rescale(&mut self, ctx: u32) {
        let old_ns = self.ctx_num_stats(ctx) as usize;
        let stats = self.ctx_stats(ctx);
        let mut p = self.found_state;
        while p != stats {
            self.swap_states(p, p - 6);
            p -= 6;
        }
        let mut s0 = self.r_state(stats);
        s0.freq = s0.freq.wrapping_add(4);
        self.w_state(stats, s0);
        let mut summ = self.ctx_summ_freq(ctx).wrapping_add(4);
        let mut esc_freq = summ.wrapping_sub(s0.freq as u16);
        let adder = u8::from(self.order_fall != 0);
        s0.freq = (s0.freq.wrapping_add(adder)) >> 1;
        self.w_state(stats, s0);
        summ = s0.freq as u16;

        let mut p = stats;
        for _ in (0..old_ns - 1).rev() {
            p += 6;
            let mut st = self.r_state(p);
            esc_freq = esc_freq.wrapping_sub(st.freq as u16);
            st.freq = (st.freq.wrapping_add(adder)) >> 1;
            self.w_state(p, st);
            summ = summ.wrapping_add(st.freq as u16);
            let prev = self.r_state(p - 6);
            if st.freq > prev.freq {
                let mut p1 = p;
                while p1 != stats && st.freq > self.r_state(p1 - 6).freq {
                    let prev_st = self.r_state(p1 - 6);
                    self.w_state(p1, prev_st);
                    p1 -= 6;
                }
                self.w_state(p1, st);
            }
        }

        if self.r_state(p).freq == 0 {
            let mut removed = 0u16;
            while p >= stats && self.r_state(p).freq == 0 {
                removed += 1;
                p -= 6;
            }
            esc_freq = esc_freq.wrapping_add(removed);
            let new_ns = (old_ns as u16) - removed;
            self.set_ctx_num_stats(ctx, new_ns);
            if new_ns == 1 {
                let mut tmp = self.r_state(stats);
                while esc_freq > 1 {
                    tmp.freq -= tmp.freq >> 1;
                    esc_freq >>= 1;
                }
                self.sa.free_units(stats, (old_ns + 1) >> 1);
                let os = self.ctx_one_state(ctx);
                self.w_state(os, tmp);
                self.found_state = os;
                return;
            }
        }
        esc_freq = esc_freq.wrapping_sub(esc_freq >> 1);
        summ = summ.wrapping_add(esc_freq);
        self.set_ctx_summ_freq(ctx, summ);
        let new_ns = self.ctx_num_stats(ctx) as usize;
        let n0 = (old_ns + 1) >> 1;
        let n1 = (new_ns + 1) >> 1;
        if n0 != n1 {
            let new_stats = self.sa.shrink_units(stats, n0, n1);
            self.set_ctx_stats(ctx, new_stats);
        }
        self.found_state = self.ctx_stats(ctx);
    }

    fn create_successors(&mut self, skip: bool, p1_opt: Option<u32>) -> u32 {
        let fs = self.r_state(self.found_state);
        let up_branch = fs.successor;
        let mut pc = self.min_ctx;
        let mut ps = [0u32; MAX_O];
        let mut ps_len = 0usize;

        if !skip {
            ps[ps_len] = self.found_state;
            ps_len += 1;
            if self.ctx_suffix(pc) == NULL_OFF {
                return self.finish_create_successors(pc, up_branch, &ps[..ps_len]);
            }
        }

        let mut p;
        let mut first_entry = true;
        if let Some(p1) = p1_opt {
            p = p1;
            pc = self.ctx_suffix(pc);
        } else {
            first_entry = false;
            p = 0;
        }

        loop {
            if !first_entry {
                pc = self.ctx_suffix(pc);
                if self.ctx_num_stats(pc) != 1 {
                    p = self.ctx_stats(pc);
                    while self.r_state(p).symbol != fs.symbol {
                        p += 6;
                    }
                } else {
                    p = self.ctx_one_state(pc);
                }
            }
            first_entry = false;

            let succ = self.r_state(p).successor;
            if succ != up_branch {
                pc = succ;
                break;
            }
            if ps_len >= MAX_O {
                return NULL_OFF;
            }
            ps[ps_len] = p;
            ps_len += 1;
            if self.ctx_suffix(pc) == NULL_OFF {
                break;
            }
        }

        if ps_len == 0 {
            return pc;
        }
        self.finish_create_successors(pc, up_branch, &ps[..ps_len])
    }

    fn finish_create_successors(&mut self, mut pc: u32, up_branch: u32, ps: &[u32]) -> u32 {
        if ps.is_empty() {
            return pc;
        }
        let up_sym = self.sa.heap[up_branch as usize];
        let mut up_state = State {
            symbol: up_sym,
            freq: 0,
            successor: up_branch + 1,
        };
        if self.ctx_num_stats(pc) != 1 {
            if pc <= self.sa.p_text {
                return NULL_OFF;
            }
            let mut p = self.ctx_stats(pc);
            while self.r_state(p).symbol != up_sym {
                p += 6;
            }
            let cf = (self.r_state(p).freq as u32).saturating_sub(1);
            let s0 = (self.ctx_summ_freq(pc) as u32)
                .wrapping_sub(self.ctx_num_stats(pc) as u32)
                .wrapping_sub(cf);
            let extra = if s0 == 0 {
                0
            } else if 2 * cf <= s0 {
                u32::from(5 * cf > s0)
            } else {
                (2 * cf + 3 * s0 - 1) / (2 * s0)
            };
            up_state.freq = (1 + extra) as u8;
        } else {
            up_state.freq = self.r_state(self.ctx_one_state(pc)).freq;
        }

        for &p_slot in ps.iter().rev() {
            pc = self.create_child(pc, p_slot, up_state);
            if pc == NULL_OFF {
                return NULL_OFF;
            }
        }
        pc
    }

    fn update_model(&mut self) {
        let mut fs = self.r_state(self.found_state);
        let mut p_opt = None;
        let suf = self.ctx_suffix(self.min_ctx);
        if fs.freq < MAX_FREQ / 4 && suf != NULL_OFF {
            if self.ctx_num_stats(suf) != 1 {
                let stats = self.ctx_stats(suf);
                let mut p = stats;
                if self.r_state(p).symbol != fs.symbol {
                    loop {
                        p += 6;
                        if self.r_state(p).symbol == fs.symbol {
                            break;
                        }
                    }
                    if self.r_state(p).freq >= self.r_state(p - 6).freq {
                        self.swap_states(p, p - 6);
                        p -= 6;
                    }
                }
                let mut ps = self.r_state(p);
                if ps.freq < MAX_FREQ - 9 {
                    ps.freq += 2;
                    self.w_state(p, ps);
                    let sf = self.ctx_summ_freq(suf);
                    self.set_ctx_summ_freq(suf, sf.wrapping_add(2));
                }
                p_opt = Some(p);
            } else {
                let p = self.ctx_one_state(suf);
                let mut ps = self.r_state(p);
                ps.freq += u8::from(ps.freq < 32);
                self.w_state(p, ps);
                p_opt = Some(p);
            }
        }

        if self.order_fall == 0 {
            let succ = self.create_successors(true, p_opt);
            let mut f = self.r_state(self.found_state);
            f.successor = succ;
            self.w_state(self.found_state, f);
            if succ == NULL_OFF {
                self.restart_model_rare();
                self.esc_count = 0;
                return;
            }
            self.min_ctx = succ;
            self.max_ctx = succ;
            return;
        }

        let pt = self.sa.p_text;
        self.sa.heap[pt as usize] = fs.symbol;
        self.sa.p_text += 1;
        let mut successor = self.sa.p_text;
        if self.sa.p_text >= self.sa.units_start {
            self.restart_model_rare();
            self.esc_count = 0;
            return;
        }

        if fs.successor != NULL_OFF {
            if fs.successor <= self.sa.p_text {
                fs.successor = self.create_successors(false, p_opt);
                if fs.successor == NULL_OFF {
                    self.restart_model_rare();
                    self.esc_count = 0;
                    return;
                }
            }
            self.order_fall -= 1;
            if self.order_fall == 0 {
                successor = fs.successor;
                if self.max_ctx != self.min_ctx {
                    self.sa.p_text -= 1;
                }
            }
        } else {
            let mut f = self.r_state(self.found_state);
            f.successor = successor;
            self.w_state(self.found_state, f);
            fs.successor = self.min_ctx;
        }

        let ns = self.ctx_num_stats(self.min_ctx) as u32;
        let s0 = (self.ctx_summ_freq(self.min_ctx) as u32)
            .wrapping_sub(ns)
            .wrapping_sub((fs.freq as u32).saturating_sub(1));

        let mut pc = self.max_ctx;
        while pc != self.min_ctx {
            let ns1 = self.ctx_num_stats(pc) as usize;
            if ns1 != 1 {
                if (ns1 & 1) == 0 {
                    let old_stats = self.ctx_stats(pc);
                    let new_stats = self.sa.expand_units(old_stats, ns1 >> 1);
                    if new_stats == NULL_OFF {
                        self.restart_model_rare();
                        self.esc_count = 0;
                        return;
                    }
                    self.set_ctx_stats(pc, new_stats);
                }
                let mut summ = self.ctx_summ_freq(pc) as u32;
                let inc = u32::from(2 * (ns1 as u32) < ns)
                    + 2 * u32::from(4 * (ns1 as u32) <= ns && summ <= 8 * (ns1 as u32));
                summ += inc;
                self.set_ctx_summ_freq(pc, summ as u16);
            } else {
                let p = self.sa.alloc_units(1);
                if p == NULL_OFF {
                    self.restart_model_rare();
                    self.esc_count = 0;
                    return;
                }
                let mut os = self.r_state(self.ctx_one_state(pc));
                self.w_state(p, os);
                self.set_ctx_stats(pc, p);
                if os.freq < MAX_FREQ / 4 - 1 {
                    os.freq += os.freq;
                } else {
                    os.freq = MAX_FREQ - 4;
                }
                self.w_state(p, os);
                let summ = (os.freq as i32) + self.init_esc + i32::from(ns > 3);
                self.set_ctx_summ_freq(pc, summ as u16);
            }

            let summ = self.ctx_summ_freq(pc) as u32;
            let mut cf = 2 * (fs.freq as u32) * (summ + 6);
            let sf = s0.wrapping_add(summ);
            if cf < 6 * sf {
                cf = 1 + u32::from(cf > sf) + u32::from(cf >= 4 * sf);
                self.set_ctx_summ_freq(pc, (summ + 3) as u16);
            } else {
                cf = 4
                    + u32::from(cf >= 9 * sf)
                    + u32::from(cf >= 12 * sf)
                    + u32::from(cf >= 15 * sf);
                self.set_ctx_summ_freq(pc, (summ + cf) as u16);
            }
            let p = self.ctx_stats(pc) + (ns1 as u32) * 6;
            self.w_state(
                p,
                State {
                    symbol: fs.symbol,
                    freq: cf as u8,
                    successor,
                },
            );
            self.set_ctx_num_stats(pc, (ns1 + 1) as u16);
            pc = self.ctx_suffix(pc);
        }

        self.max_ctx = fs.successor;
        self.min_ctx = fs.successor;
    }

    fn decode_bin_symbol(&mut self, ctx: u32) {
        let os = self.ctx_one_state(ctx);
        let mut rs = self.r_state(os);
        let fs_sym = self.r_state(self.found_state).symbol;
        self.hi_bits_flag = self.hb2flag[fs_sym as usize];
        let suf = self.ctx_suffix(ctx);
        let suf_ns = self.ctx_num_stats(suf) as usize;
        let idx1 = (rs.freq as usize).saturating_sub(1).min(127);
        let idx2 = (self.prev_success as usize)
            + (self.ns2bs_indx[suf_ns.saturating_sub(1).min(255)] as usize)
            + (self.hi_bits_flag as usize)
            + 2 * (self.hb2flag[rs.symbol as usize] as usize)
            + (((self.run_length >> 26) & 0x20) as usize);
        let bs = self.bin_summ[idx1][idx2 & 63];
        if self.coder.get_current_shift_count(TOT_BITS) < (bs as u32) {
            self.found_state = os;
            if rs.freq < 128 {
                rs.freq += 1;
                self.w_state(os, rs);
            }
            self.coder.low_count = 0;
            self.coder.high_count = bs as u32;
            self.bin_summ[idx1][idx2 & 63] =
                bs.wrapping_add(INTERVAL)
                    .wrapping_sub(get_mean(bs, PERIOD_BITS, 2));
            self.prev_success = 1;
            self.run_length += 1;
        } else {
            self.coder.low_count = bs as u32;
            let new_bs = bs.wrapping_sub(get_mean(bs, PERIOD_BITS, 2));
            self.bin_summ[idx1][idx2 & 63] = new_bs;
            self.coder.high_count = BIN_SCALE as u32;
            self.init_esc = EXP_ESCAPE[(new_bs >> 10) as usize] as i32;
            self.num_masked = 1;
            self.char_mask[rs.symbol as usize] = self.esc_count;
            self.prev_success = 0;
            self.found_state = NULL_OFF;
        }
    }

    fn update1(&mut self, ctx: u32, p: u32) {
        self.found_state = p;
        let mut ps = self.r_state(p);
        ps.freq = ps.freq.wrapping_add(4);
        self.w_state(p, ps);
        let sf = self.ctx_summ_freq(ctx).wrapping_add(4);
        self.set_ctx_summ_freq(ctx, sf);
        if ps.freq > self.r_state(p - 6).freq {
            self.swap_states(p, p - 6);
            self.found_state = p - 6;
            if self.r_state(p - 6).freq > MAX_FREQ {
                self.rescale(ctx);
            }
        }
    }

    fn decode_symbol1(&mut self, ctx: u32) -> bool {
        self.coder.scale = self.ctx_summ_freq(ctx) as u32;
        let stats = self.ctx_stats(ctx);
        let num_stats = self.ctx_num_stats(ctx) as usize;
        if !(2..=256).contains(&num_stats) {
            return false;
        }
        let Some(states) = self
            .sa
            .heap
            .get(stats as usize..stats as usize + 6 * num_stats)
        else {
            return false;
        };
        let count = self.coder.get_current_count();
        if count >= self.coder.scale {
            return false;
        }
        let mut hi_cnt = states[1] as u32;
        if count < hi_cnt {
            self.coder.high_count = hi_cnt;
            self.prev_success = u8::from(2 * hi_cnt > self.coder.scale);
            self.run_length += self.prev_success as i32;
            let new_freq = hi_cnt + 4;
            self.sa.heap[stats as usize + 1] = new_freq as u8;
            self.found_state = stats;
            let sf = self.ctx_summ_freq(ctx).wrapping_add(4);
            self.set_ctx_summ_freq(ctx, sf);
            if new_freq > MAX_FREQ as u32 {
                self.rescale(ctx);
            }
            self.coder.low_count = 0;
            return true;
        } else if self.found_state == NULL_OFF {
            return false;
        }
        self.prev_success = 0;
        for (i, state) in states.chunks_exact(6).enumerate().skip(1) {
            let low = hi_cnt;
            hi_cnt += state[1] as u32;
            if hi_cnt > count {
                self.coder.high_count = hi_cnt;
                self.coder.low_count = low;
                self.update1(ctx, stats + (6 * i) as u32);
                return true;
            }
        }
        let sym = self.r_state(self.found_state).symbol;
        self.hi_bits_flag = self.hb2flag[sym as usize];
        self.coder.low_count = hi_cnt;
        self.num_masked = num_stats as i32;
        self.found_state = NULL_OFF;
        for state in states.chunks_exact(6) {
            self.char_mask[state[0] as usize] = self.esc_count;
        }
        self.coder.high_count = self.coder.scale;
        true
    }

    fn update2(&mut self, ctx: u32, p: u32) {
        self.found_state = p;
        let mut ps = self.r_state(p);
        ps.freq = ps.freq.wrapping_add(4);
        self.w_state(p, ps);
        let sf = self.ctx_summ_freq(ctx).wrapping_add(4);
        self.set_ctx_summ_freq(ctx, sf);
        if ps.freq > MAX_FREQ {
            self.rescale(ctx);
        }
        self.esc_count = self.esc_count.wrapping_add(1);
        self.run_length = self.init_rl;
    }

    fn decode_symbol2(&mut self, ctx: u32) -> bool {
        let num_stats = self.ctx_num_stats(ctx) as i32;
        let diff = num_stats - self.num_masked;
        if diff <= 0 || num_stats > 256 || diff > num_stats {
            return false;
        }
        let see_idx = if num_stats != 256 {
            let suf = self.ctx_suffix(ctx);
            let suf_ns = self.ctx_num_stats(suf) as i32;
            let row = self.ns2indx[(diff - 1) as usize] as usize;
            let col = usize::from(diff < suf_ns - num_stats)
                + 2 * usize::from((self.ctx_summ_freq(ctx) as i32) < 11 * num_stats)
                + 4 * usize::from(self.num_masked > diff)
                + (self.hi_bits_flag as usize);
            self.coder.scale = self.see2_cont[row][col].get_mean();
            Some((row, col))
        } else {
            self.coder.scale = 1;
            None
        };

        // Reutilizar los índices de estados sin inicializar 1 KiB por símbolo.
        let start = self.ctx_stats(ctx);
        let mut ps_len = 0usize;
        let mut hi_cnt = 0u32;
        let Some(states) = self
            .sa
            .heap
            .get(start as usize..start as usize + num_stats as usize * 6)
        else {
            return false;
        };
        for (i, state) in states.chunks_exact(6).enumerate() {
            if self.char_mask[state[0] as usize] != self.esc_count {
                hi_cnt += state[1] as u32;
                self.unmasked[ps_len] = start + (i * 6) as u32;
                ps_len += 1;
                if ps_len == diff as usize {
                    break;
                }
            }
        }
        if ps_len != diff as usize {
            return false;
        }
        self.coder.scale += hi_cnt;
        let count = self.coder.get_current_count();
        if count >= self.coder.scale {
            return false;
        }
        if count < hi_cnt {
            let mut acc = 0u32;
            let mut chosen = 0u32;
            for &slot in &self.unmasked[..ps_len] {
                let f = self.r_state(slot).freq as u32;
                acc += f;
                if acc > count {
                    chosen = slot;
                    self.coder.high_count = acc;
                    self.coder.low_count = acc - f;
                    break;
                }
            }
            if let Some((row, col)) = see_idx {
                self.see2_cont[row][col].update();
            }
            self.update2(ctx, chosen);
        } else {
            self.coder.low_count = hi_cnt;
            self.coder.high_count = self.coder.scale;
            for &slot in &self.unmasked[..ps_len] {
                let sym = self.r_state(slot).symbol;
                self.char_mask[sym as usize] = self.esc_count;
            }
            if let Some((row, col)) = see_idx {
                self.see2_cont[row][col].summ = self.see2_cont[row][col]
                    .summ
                    .wrapping_add(self.coder.scale as u16);
            }
            self.num_masked = num_stats;
        }
        true
    }

    pub fn decode_init(&mut self, inp: &mut BitInput<'_>, esc_char: &mut u8) -> bool {
        let mut max_order = get_char(inp) as i32;
        let reset = (max_order & 0x20) != 0;
        let max_mb = if reset {
            get_char(inp) as usize
        } else if self.sa.sub_allocator_size == 0 {
            return false;
        } else {
            0
        };
        if (max_order & 0x40) != 0 {
            *esc_char = get_char(inp);
        }
        self.coder.init_decoder(inp);
        if reset {
            max_order = (max_order & 0x1F) + 1;
            if max_order > 16 {
                max_order = 16 + (max_order - 16) * 3;
            }
            if max_order == 1 {
                self.sa.stop();
                return false;
            }
            self.sa.start(max_mb + 1);
            if !self.start_model_rare(max_order) {
                return false;
            }
        }
        self.min_ctx != NULL_OFF
    }

    pub fn decode_char(&mut self, inp: &mut BitInput<'_>) -> Option<u8> {
        if inp.in_addr > inp.end() {
            return None;
        }
        if !self.sa.valid_ptr(self.min_ctx) {
            return None;
        }
        let ctx = self.min_ctx;
        if self.ctx_num_stats(ctx) != 1 {
            let stats = self.ctx_stats(ctx);
            if !self.sa.valid_ptr(stats) || !self.decode_symbol1(ctx) {
                return None;
            }
        } else {
            self.decode_bin_symbol(ctx);
        }
        self.coder.decode();
        while self.found_state == NULL_OFF {
            self.coder.normalize(inp);
            loop {
                self.order_fall += 1;
                self.min_ctx = self.ctx_suffix(self.min_ctx);
                if !self.sa.valid_ptr(self.min_ctx) {
                    return None;
                }
                if (self.ctx_num_stats(self.min_ctx) as i32) != self.num_masked {
                    break;
                }
            }
            let c = self.min_ctx;
            if !self.decode_symbol2(c) {
                return None;
            }
            self.coder.decode();
        }
        let state = self.r_state(self.found_state);
        let symbol = state.symbol;
        let succ = state.successor;
        if self.order_fall == 0 && succ > self.sa.p_text {
            self.min_ctx = succ;
            self.max_ctx = succ;
        } else {
            self.update_model();
            if self.esc_count == 0 {
                self.esc_count = 1;
                self.char_mask.fill(0);
            }
        }
        self.coder.normalize(inp);
        Some(symbol)
    }

    pub fn clean_up(&mut self) {
        self.sa.stop();
        self.sa.start(1);
        let _ = self.start_model_rare(2);
    }
}
