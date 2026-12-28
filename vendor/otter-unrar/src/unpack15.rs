// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Port fiel de `unpack15.cpp` (UnRAR 7.2.4): descompresor RAR 1.5 (v15).

use crate::bit_input::BitInput;

const STARTL1: usize = 2;
const DEC_L1: [u32; 11] = [
    0x8000, 0xa000, 0xc000, 0xd000, 0xe000, 0xea00, 0xee00, 0xf000, 0xf200, 0xf200, 0xffff,
];
const POS_L1: [u32; 13] = [0, 0, 0, 2, 3, 5, 7, 11, 16, 20, 24, 32, 32];

const STARTL2: usize = 3;
const DEC_L2: [u32; 10] = [
    0xa000, 0xc000, 0xd000, 0xe000, 0xea00, 0xee00, 0xf000, 0xf200, 0xf240, 0xffff,
];
const POS_L2: [u32; 13] = [0, 0, 0, 0, 5, 7, 9, 13, 18, 22, 26, 34, 36];

const STARTHF0: usize = 4;
const DEC_HF0: [u32; 9] = [
    0x8000, 0xc000, 0xe000, 0xf200, 0xf200, 0xf200, 0xf200, 0xf200, 0xffff,
];
const POS_HF0: [u32; 13] = [0, 0, 0, 0, 0, 8, 16, 24, 33, 33, 33, 33, 33];

const STARTHF1: usize = 5;
const DEC_HF1: [u32; 8] = [
    0x2000, 0xc000, 0xe000, 0xf000, 0xf200, 0xf200, 0xf7e0, 0xffff,
];
const POS_HF1: [u32; 13] = [0, 0, 0, 0, 0, 0, 4, 44, 60, 76, 80, 80, 127];

const STARTHF2: usize = 5;
const DEC_HF2: [u32; 8] = [
    0x1000, 0x2400, 0x8000, 0xc000, 0xfa00, 0xffff, 0xffff, 0xffff,
];
const POS_HF2: [u32; 13] = [0, 0, 0, 0, 0, 0, 2, 7, 53, 117, 233, 0, 0];

const STARTHF3: usize = 6;
const DEC_HF3: [u32; 7] = [0x800, 0x2400, 0xee00, 0xfe80, 0xffff, 0xffff, 0xffff];
const POS_HF3: [u32; 13] = [0, 0, 0, 0, 0, 0, 0, 2, 16, 218, 251, 0, 0];

const STARTHF4: usize = 8;
const DEC_HF4: [u32; 6] = [0xff00, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff];
const POS_HF4: [u32; 13] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0];

const SHORT_LEN1: [usize; 16] = [1, 3, 4, 4, 5, 6, 7, 8, 8, 4, 4, 5, 6, 6, 4, 0];
const SHORT_XOR1: [u32; 15] = [
    0, 0xa0, 0xd0, 0xe0, 0xf0, 0xf8, 0xfc, 0xfe, 0xff, 0xc0, 0x80, 0x90, 0x98, 0x9c, 0xb0,
];
const SHORT_LEN2: [usize; 16] = [2, 3, 3, 3, 4, 4, 5, 6, 6, 4, 4, 5, 6, 6, 4, 0];
const SHORT_XOR2: [u32; 15] = [
    0, 0x40, 0x60, 0xa0, 0xd0, 0xe0, 0xf0, 0xf8, 0xfc, 0xc0, 0x80, 0x90, 0x98, 0x9c, 0xb0,
];

pub struct Unpacker15 {
    window: Vec<u8>,
    win_mask: usize,
    pub(crate) win_size: usize,
    unp_ptr: usize,
    wr_ptr: usize,
    prev_ptr: usize,
    first_win_done: bool,
    dest_unp_size: i64,

    old_dist: [usize; 4],
    old_dist_ptr: usize,
    last_dist: usize,
    last_length: usize,

    ch_set: [u16; 256],
    ch_set_a: [u16; 256],
    ch_set_b: [u16; 256],
    ch_set_c: [u16; 256],
    n_to_pl: [u8; 256],
    n_to_pl_b: [u8; 256],
    n_to_pl_c: [u8; 256],

    flag_buf: u32,
    avr_plc: u32,
    avr_plc_b: u32,
    avr_ln1: u32,
    avr_ln2: u32,
    avr_ln3: u32,
    buf60: i32,
    num_huf: i32,
    st_mode: i32,
    l_count: i32,
    flags_cnt: i32,
    nhfb: u32,
    nlzb: u32,
    max_dist3: usize,
}

impl Unpacker15 {
    pub fn new(win_size: usize) -> Self {
        let win_size = win_size.max(0x10000).next_power_of_two();
        Self {
            window: vec![0u8; win_size],
            win_mask: win_size - 1,
            win_size,
            unp_ptr: 0,
            wr_ptr: 0,
            prev_ptr: 0,
            first_win_done: false,
            dest_unp_size: 0,
            old_dist: [0; 4],
            old_dist_ptr: 0,
            last_dist: 0,
            last_length: 0,
            ch_set: [0; 256],
            ch_set_a: [0; 256],
            ch_set_b: [0; 256],
            ch_set_c: [0; 256],
            n_to_pl: [0; 256],
            n_to_pl_b: [0; 256],
            n_to_pl_c: [0; 256],
            flag_buf: 0,
            avr_plc: 0x3500,
            avr_plc_b: 0,
            avr_ln1: 0,
            avr_ln2: 0,
            avr_ln3: 0,
            buf60: 0,
            num_huf: 0,
            st_mode: 0,
            l_count: 0,
            flags_cnt: 0,
            nhfb: 0x80,
            nlzb: 0x80,
            max_dist3: 0x2001,
        }
    }

    fn flush_window(&mut self, out: &mut impl FnMut(&[u8])) {
        if self.unp_ptr < self.wr_ptr {
            out(&self.window[self.wr_ptr..self.win_size]);
            if self.unp_ptr > 0 {
                out(&self.window[0..self.unp_ptr]);
            }
        } else if self.unp_ptr > self.wr_ptr {
            out(&self.window[self.wr_ptr..self.unp_ptr]);
        }
        self.wr_ptr = self.unp_ptr;
    }

    fn unp_init_data_15(&mut self, solid: bool) {
        if !solid {
            self.avr_plc_b = 0;
            self.avr_ln1 = 0;
            self.avr_ln2 = 0;
            self.avr_ln3 = 0;
            self.num_huf = 0;
            self.buf60 = 0;
            self.avr_plc = 0x3500;
            self.max_dist3 = 0x2001;
            self.nhfb = 0x80;
            self.nlzb = 0x80;
            self.old_dist = [0; 4];
            self.old_dist_ptr = 0;
            self.last_dist = 0;
            self.last_length = 0;
            self.prev_ptr = 0;
            self.first_win_done = false;
            self.wr_ptr = 0;
        }
        self.flags_cnt = 0;
        self.flag_buf = 0;
        self.st_mode = 0;
        self.l_count = 0;
    }

    fn corr_huff(char_set: &mut [u16; 256], num_to_place: &mut [u8; 256]) {
        let mut idx = 0usize;
        for i in (0..=7u16).rev() {
            for _ in 0..32 {
                char_set[idx] = (char_set[idx] & !0xff) | i;
                idx += 1;
            }
        }
        num_to_place.fill(0);
        for i in (0..=6usize).rev() {
            num_to_place[i] = ((7 - i) * 32) as u8;
        }
    }

    fn init_huff(&mut self) {
        for i in 0..256u16 {
            let idx = i as usize;
            self.ch_set[idx] = i << 8;
            self.ch_set_b[idx] = i << 8;
            self.ch_set_a[idx] = i;
            self.ch_set_c[idx] = ((!i).wrapping_add(1) & 0xff) << 8;
        }
        self.n_to_pl.fill(0);
        self.n_to_pl_b.fill(0);
        self.n_to_pl_c.fill(0);
        Self::corr_huff(&mut self.ch_set_b, &mut self.n_to_pl_b);
    }

    fn copy_string15(&mut self, distance: usize, mut length: usize) {
        self.dest_unp_size -= length as i64;
        if (!self.first_win_done && distance > self.unp_ptr)
            || distance > self.win_size
            || distance == 0
        {
            while length > 0 {
                length -= 1;
                self.window[self.unp_ptr] = 0;
                self.unp_ptr = (self.unp_ptr + 1) & self.win_mask;
            }
        } else {
            while length > 0 {
                length -= 1;
                let src = self.unp_ptr.wrapping_sub(distance) & self.win_mask;
                self.window[self.unp_ptr] = self.window[src];
                self.unp_ptr = (self.unp_ptr + 1) & self.win_mask;
            }
        }
    }

    fn decode_num(
        inp: &mut BitInput,
        num: u32,
        mut start_pos: usize,
        dec_tab: &[u32],
        pos_tab: &[u32],
    ) -> u32 {
        let num = num & 0xfff0;
        let mut i = 0usize;
        while i < dec_tab.len() && dec_tab[i] <= num {
            start_pos += 1;
            i += 1;
        }
        inp.addbits(start_pos);
        let prev = if i > 0 { dec_tab[i - 1] } else { 0 };
        ((num.wrapping_sub(prev)) >> (16 - start_pos)) + pos_tab[start_pos]
    }

    fn get_flags_buf(&mut self, inp: &mut BitInput) {
        let flags_place =
            Self::decode_num(inp, inp.getbits(), STARTHF2, &DEC_HF2, &POS_HF2) as usize;
        if flags_place >= self.ch_set_c.len() {
            return;
        }
        let mut flags: u32;
        let mut new_flags_place: usize;
        loop {
            flags = self.ch_set_c[flags_place] as u32;
            self.flag_buf = flags >> 8;
            let low = (flags & 0xff) as usize;
            new_flags_place = self.n_to_pl_c[low] as usize;
            self.n_to_pl_c[low] = self.n_to_pl_c[low].wrapping_add(1);
            flags = flags.wrapping_add(1);
            if (flags & 0xff) != 0 {
                break;
            }
            Self::corr_huff(&mut self.ch_set_c, &mut self.n_to_pl_c);
        }
        self.ch_set_c[flags_place] = self.ch_set_c[new_flags_place];
        self.ch_set_c[new_flags_place] = flags as u16;
    }

    #[inline]
    fn get_short_len1(&self, pos: usize) -> usize {
        if pos == 1 {
            (self.buf60 + 3) as usize
        } else {
            SHORT_LEN1[pos]
        }
    }

    #[inline]
    fn get_short_len2(&self, pos: usize) -> usize {
        if pos == 3 {
            (self.buf60 + 3) as usize
        } else {
            SHORT_LEN2[pos]
        }
    }

    fn short_lz(&mut self, inp: &mut BitInput) {
        self.num_huf = 0;
        let mut bit_field = inp.getbits();
        if self.l_count == 2 {
            inp.addbits(1);
            if bit_field >= 0x8000 {
                self.copy_string15(self.last_dist, self.last_length);
                return;
            }
            bit_field <<= 1;
            self.l_count = 0;
        }
        bit_field >>= 8;

        let mut length = 0usize;
        if self.avr_ln1 < 37 {
            while length < 15 {
                let sl = self.get_short_len1(length);
                if ((bit_field ^ SHORT_XOR1[length]) & (!(0xffu32 >> sl))) == 0 {
                    break;
                }
                length += 1;
            }
            let sl = self.get_short_len1(length);
            inp.addbits(sl);
        } else {
            while length < 15 {
                let sl = self.get_short_len2(length);
                if ((bit_field ^ SHORT_XOR2[length]) & (!(0xffu32 >> sl))) == 0 {
                    break;
                }
                length += 1;
            }
            let sl = self.get_short_len2(length);
            inp.addbits(sl);
        }

        if length >= 9 {
            if length == 9 {
                self.l_count += 1;
                self.copy_string15(self.last_dist, self.last_length);
                return;
            }
            if length == 14 {
                self.l_count = 0;
                let len =
                    (Self::decode_num(inp, inp.getbits(), STARTL2, &DEC_L2, &POS_L2) + 5) as usize;
                let dist = ((inp.getbits() >> 1) | 0x8000) as usize;
                inp.addbits(15);
                self.last_length = len;
                self.last_dist = dist;
                self.copy_string15(dist, len);
                return;
            }
            self.l_count = 0;
            let save_length = length;
            let dist = self.old_dist[self.old_dist_ptr.wrapping_sub(length - 9) & 3];
            let mut len =
                (Self::decode_num(inp, inp.getbits(), STARTL1, &DEC_L1, &POS_L1) + 2) as usize;
            if len == 0x101 && save_length == 10 {
                self.buf60 ^= 1;
                return;
            }
            if dist > 256 {
                len += 1;
            }
            if dist >= self.max_dist3 {
                len += 1;
            }
            self.old_dist[self.old_dist_ptr] = dist;
            self.old_dist_ptr = (self.old_dist_ptr + 1) & 3;
            self.last_length = len;
            self.last_dist = dist;
            self.copy_string15(dist, len);
            return;
        }

        self.l_count = 0;
        self.avr_ln1 += length as u32;
        self.avr_ln1 -= self.avr_ln1 >> 4;

        let mut distance_place =
            (Self::decode_num(inp, inp.getbits(), STARTHF2, &DEC_HF2, &POS_HF2) & 0xff) as usize;
        let mut distance = self.ch_set_a[distance_place] as usize;
        if distance_place > 0 {
            distance_place -= 1;
            let last_distance = self.ch_set_a[distance_place];
            self.ch_set_a[distance_place + 1] = last_distance;
            self.ch_set_a[distance_place] = distance as u16;
        }
        let len = length + 2;
        distance += 1;
        self.old_dist[self.old_dist_ptr] = distance;
        self.old_dist_ptr = (self.old_dist_ptr + 1) & 3;
        self.last_length = len;
        self.last_dist = distance;
        self.copy_string15(distance, len);
    }

    fn long_lz(&mut self, inp: &mut BitInput) {
        self.num_huf = 0;
        self.nlzb += 16;
        if self.nlzb > 0xff {
            self.nlzb = 0x90;
            self.nhfb >>= 1;
        }
        let old_avr2 = self.avr_ln2;

        let bit_field = inp.getbits();
        let mut length: u32;
        if self.avr_ln2 >= 122 {
            length = Self::decode_num(inp, bit_field, STARTL2, &DEC_L2, &POS_L2);
        } else if self.avr_ln2 >= 64 {
            length = Self::decode_num(inp, bit_field, STARTL1, &DEC_L1, &POS_L1);
        } else if bit_field < 0x100 {
            length = bit_field;
            inp.addbits(16);
        } else {
            length = 0;
            while ((bit_field << length) & 0x8000) == 0 {
                length += 1;
            }
            inp.addbits((length + 1) as usize);
        }

        self.avr_ln2 += length;
        self.avr_ln2 -= self.avr_ln2 >> 5;

        let bit_field = inp.getbits();
        let distance_place = if self.avr_plc_b > 0x28ff {
            Self::decode_num(inp, bit_field, STARTHF2, &DEC_HF2, &POS_HF2)
        } else if self.avr_plc_b > 0x6ff {
            Self::decode_num(inp, bit_field, STARTHF1, &DEC_HF1, &POS_HF1)
        } else {
            Self::decode_num(inp, bit_field, STARTHF0, &DEC_HF0, &POS_HF0)
        };

        self.avr_plc_b += distance_place;
        self.avr_plc_b -= self.avr_plc_b >> 8;

        let dp_idx = (distance_place & 0xff) as usize;
        let mut distance: u32;
        let mut new_distance_place: usize;
        loop {
            distance = self.ch_set_b[dp_idx] as u32;
            let low = (distance & 0xff) as usize;
            new_distance_place = self.n_to_pl_b[low] as usize;
            self.n_to_pl_b[low] = self.n_to_pl_b[low].wrapping_add(1);
            distance = distance.wrapping_add(1);
            if (distance & 0xff) == 0 {
                Self::corr_huff(&mut self.ch_set_b, &mut self.n_to_pl_b);
            } else {
                break;
            }
        }
        self.ch_set_b[dp_idx] = self.ch_set_b[new_distance_place];
        self.ch_set_b[new_distance_place] = distance as u16;

        let dist = (((distance & 0xff00) | (inp.getbits() >> 8)) >> 1) as usize;
        inp.addbits(7);

        let old_avr3 = self.avr_ln3;
        if length != 1 && length != 4 {
            if length == 0 && dist <= self.max_dist3 {
                self.avr_ln3 += 1;
                self.avr_ln3 -= self.avr_ln3 >> 8;
            } else if self.avr_ln3 > 0 {
                self.avr_ln3 -= 1;
            }
        }
        let mut len = (length + 3) as usize;
        if dist >= self.max_dist3 {
            len += 1;
        }
        if dist <= 256 {
            len += 8;
        }
        if old_avr3 > 0xb0 || (self.avr_plc >= 0x2a00 && old_avr2 < 0x40) {
            self.max_dist3 = 0x7f00;
        } else {
            self.max_dist3 = 0x2001;
        }
        self.old_dist[self.old_dist_ptr] = dist;
        self.old_dist_ptr = (self.old_dist_ptr + 1) & 3;
        self.last_length = len;
        self.last_dist = dist;
        self.copy_string15(dist, len);
    }

    fn huff_decode(&mut self, inp: &mut BitInput) {
        let bit_field = inp.getbits();
        let mut byte_place = if self.avr_plc > 0x75ff {
            Self::decode_num(inp, bit_field, STARTHF4, &DEC_HF4, &POS_HF4)
        } else if self.avr_plc > 0x5dff {
            Self::decode_num(inp, bit_field, STARTHF3, &DEC_HF3, &POS_HF3)
        } else if self.avr_plc > 0x35ff {
            Self::decode_num(inp, bit_field, STARTHF2, &DEC_HF2, &POS_HF2)
        } else if self.avr_plc > 0x0dff {
            Self::decode_num(inp, bit_field, STARTHF1, &DEC_HF1, &POS_HF1)
        } else {
            Self::decode_num(inp, bit_field, STARTHF0, &DEC_HF0, &POS_HF0)
        } as usize
            & 0xff;

        if self.st_mode != 0 {
            if byte_place == 0 && bit_field > 0xfff {
                byte_place = 0x100;
            }
            if byte_place == 0 {
                let bf = inp.getbits();
                inp.addbits(1);
                if (bf & 0x8000) != 0 {
                    self.num_huf = 0;
                    self.st_mode = 0;
                    return;
                } else {
                    let len = if (bf & 0x4000) != 0 { 4 } else { 3 };
                    inp.addbits(1);
                    let d = Self::decode_num(inp, inp.getbits(), STARTHF2, &DEC_HF2, &POS_HF2);
                    let dist = ((d << 5) | (inp.getbits() >> 11)) as usize;
                    inp.addbits(5);
                    self.copy_string15(dist, len);
                    return;
                }
            }
            byte_place -= 1;
        } else {
            let prev = self.num_huf;
            self.num_huf += 1;
            if prev >= 16 && self.flags_cnt == 0 {
                self.st_mode = 1;
            }
        }

        self.avr_plc += byte_place as u32;
        self.avr_plc -= self.avr_plc >> 8;
        self.nhfb += 16;
        if self.nhfb > 0xff {
            self.nhfb = 0x90;
            self.nlzb >>= 1;
        }

        self.window[self.unp_ptr] = (self.ch_set[byte_place] >> 8) as u8;
        self.unp_ptr = (self.unp_ptr + 1) & self.win_mask;
        self.dest_unp_size -= 1;

        let mut cur_byte: u32;
        let mut new_byte_place: usize;
        loop {
            cur_byte = self.ch_set[byte_place] as u32;
            let low = (cur_byte & 0xff) as usize;
            new_byte_place = self.n_to_pl[low] as usize;
            self.n_to_pl[low] = self.n_to_pl[low].wrapping_add(1);
            cur_byte = cur_byte.wrapping_add(1);
            if (cur_byte & 0xff) > 0xa1 {
                Self::corr_huff(&mut self.ch_set, &mut self.n_to_pl);
            } else {
                break;
            }
        }
        self.ch_set[byte_place] = self.ch_set[new_byte_place];
        self.ch_set[new_byte_place] = cur_byte as u16;
    }

    pub fn unpack_entry(
        &mut self,
        mut inp: &mut BitInput<'_>,
        unpacked_size: u64,
        solid: bool,
        mut out: impl FnMut(&[u8]),
    ) -> Result<(), &'static str> {
        self.unp_init_data_15(solid);
        if !solid {
            self.init_huff();
            self.unp_ptr = 0;
        } else {
            self.unp_ptr = self.wr_ptr;
        }

        self.dest_unp_size = (unpacked_size as i64) - 1;
        if unpacked_size == 0 {
            return Ok(());
        }

        if self.dest_unp_size >= 0 {
            self.get_flags_buf(&mut inp);
            self.flags_cnt = 8;
        }

        while self.dest_unp_size >= 0 {
            self.unp_ptr &= self.win_mask;
            self.first_win_done |= self.prev_ptr > self.unp_ptr;
            self.prev_ptr = self.unp_ptr;

            if inp.in_addr > inp.end() {
                break;
            }
            if ((self.wr_ptr.wrapping_sub(self.unp_ptr)) & self.win_mask) < 270
                && self.wr_ptr != self.unp_ptr
            {
                crate::limits::check_time()?;
                self.flush_window(&mut out);
            }

            if self.st_mode != 0 {
                self.huff_decode(&mut inp);
                continue;
            }

            self.flags_cnt -= 1;
            if self.flags_cnt < 0 {
                self.get_flags_buf(&mut inp);
                self.flags_cnt = 7;
            }

            if (self.flag_buf & 0x80) != 0 {
                self.flag_buf <<= 1;
                if self.nlzb > self.nhfb {
                    self.long_lz(&mut inp);
                } else {
                    self.huff_decode(&mut inp);
                }
            } else {
                self.flag_buf <<= 1;
                self.flags_cnt -= 1;
                if self.flags_cnt < 0 {
                    self.get_flags_buf(&mut inp);
                    self.flags_cnt = 7;
                }
                if (self.flag_buf & 0x80) != 0 {
                    self.flag_buf <<= 1;
                    if self.nlzb > self.nhfb {
                        self.huff_decode(&mut inp);
                    } else {
                        self.long_lz(&mut inp);
                    }
                } else {
                    self.flag_buf <<= 1;
                    self.short_lz(&mut inp);
                }
            }
        }

        self.flush_window(&mut out);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_num_matches_tables() {
        let data = [0x08u8, 0x00, 0x00, 0x00];
        let mut inp = BitInput::new(&data);
        // 0x0800 < DEC_HF2[0] (0x1000) -> start_pos=5, (0x0800 >> 11) + 0 = 1
        let bits = inp.getbits();
        let v = Unpacker15::decode_num(&mut inp, bits, STARTHF2, &DEC_HF2, &POS_HF2);
        assert_eq!(v, 1);
        assert_eq!(inp.in_bit, 5);
    }

    #[test]
    fn unpack15_empty_and_huff_literals() {
        let mut u = Unpacker15::new(0x10000);
        let mut out = Vec::new();
        u.unpack_entry(&mut BitInput::new(&[]), 0, false, |c| {
            out.extend_from_slice(c)
        })
        .unwrap();
        assert!(out.is_empty());

        // 5 bits: 0b00001 (0x0800) -> FlagsPlace = 1 -> ChSetC[1] = 0xff00 -> FlagBuf = 0xff
        // Luego 8 símbolos HuffDecode con bits en 0 -> BytePlace = 0..
        let packed = [0x08u8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        u.unpack_entry(&mut BitInput::new(&packed), 4, false, |c| {
            out.extend_from_slice(c)
        })
        .unwrap();
        assert_eq!(out, vec![0, 0, 0, 0]);
    }
}
