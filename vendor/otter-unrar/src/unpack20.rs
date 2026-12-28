// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Port fiel de `unpack20.cpp` (UnRAR 7.2.4): descompresor RAR 2.x (v20 / v26),
// incluyendo predictor de audio multicanal (`DecodeAudio`).

use crate::bit_input::BitInput;
use crate::unpack50::{decode_number, make_decode_tables, DecodeTable};

const NC20: usize = 298;
const DC20: usize = 48;
const RC20: usize = 28;
const BC20: usize = 19;
const MC20: usize = 257;

const L_DECODE: [usize; 28] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40, 48, 56, 64, 80, 96, 112, 128,
    160, 192, 224,
];
const L_BITS: [usize; 28] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5,
];
const D_DECODE: [usize; 48] = [
    0, 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536,
    2048, 3072, 4096, 6144, 8192, 12288, 16384, 24576, 32768, 49152, 65536, 98304, 131072, 196608,
    262144, 327680, 393216, 458752, 524288, 589824, 655360, 720896, 786432, 851968, 917504, 983040,
];
const D_BITS: [usize; 48] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13, 14, 14, 15, 15, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16,
];
const SD_DECODE: [usize; 8] = [0, 4, 8, 16, 32, 64, 128, 192];
const SD_BITS: [usize; 8] = [2, 2, 3, 4, 5, 6, 6, 6];

#[derive(Default, Clone)]
struct AudioVars {
    k1: i32,
    k2: i32,
    k3: i32,
    k4: i32,
    k5: i32,
    d1: i32,
    d2: i32,
    d3: i32,
    d4: i32,
    last_char: i32,
    last_delta: i32,
    dif: [u32; 11],
    byte_count: u32,
}

pub struct Unpacker20 {
    window: Vec<u8>,
    win_mask: usize,
    pub(crate) win_size: usize,
    unp_ptr: usize,
    wr_ptr: usize,
    prev_ptr: usize,
    first_win_done: bool,
    old_dist: [usize; 4],
    old_dist_ptr: usize,
    last_dist: usize,
    last_length: usize,
    ld: DecodeTable,
    dd: DecodeTable,
    rd: DecodeTable,
    bd: DecodeTable,
    md: [DecodeTable; 4],
    old_table: [u8; MC20 * 4],
    tables_read: bool,
    audio_block: bool,
    channels: usize,
    cur_channel: usize,
    channel_delta: i32,
    aud_v: [AudioVars; 4],
    dest_unp_size: i64,
}

impl Unpacker20 {
    pub fn new(win_size: usize) -> Self {
        let ws = win_size.next_power_of_two().max(0x10000);
        Self {
            window: vec![0u8; ws],
            win_mask: ws - 1,
            win_size: ws,
            unp_ptr: 0,
            wr_ptr: 0,
            prev_ptr: 0,
            first_win_done: false,
            old_dist: [0; 4],
            old_dist_ptr: 0,
            last_dist: 0,
            last_length: 0,
            ld: DecodeTable::default(),
            dd: DecodeTable::default(),
            rd: DecodeTable::default(),
            bd: DecodeTable::default(),
            md: std::array::from_fn(|_| DecodeTable::default()),
            old_table: [0; MC20 * 4],
            tables_read: false,
            audio_block: false,
            channels: 1,
            cur_channel: 0,
            channel_delta: 0,
            aud_v: std::array::from_fn(|_| AudioVars::default()),
            dest_unp_size: 0,
        }
    }

    #[inline]
    fn copy_string(&mut self, mut length: usize, distance: usize) {
        self.last_dist = distance;
        self.old_dist[self.old_dist_ptr] = distance;
        self.old_dist_ptr = (self.old_dist_ptr + 1) & 3;
        self.last_length = length;
        self.dest_unp_size -= length as i64;

        let mut src_ptr = self.unp_ptr.wrapping_sub(distance);
        if distance > self.unp_ptr {
            src_ptr = src_ptr.wrapping_add(self.win_size);
            if distance > self.win_size || !self.first_win_done {
                while length > 0 {
                    self.window[self.unp_ptr] = 0;
                    self.unp_ptr = (self.unp_ptr + 1) & self.win_mask;
                    length -= 1;
                }
                return;
            }
        }
        while length > 0 {
            let b = self.window[src_ptr & self.win_mask];
            self.window[self.unp_ptr] = b;
            src_ptr = src_ptr.wrapping_add(1);
            self.unp_ptr = (self.unp_ptr + 1) & self.win_mask;
            length -= 1;
        }
    }

    fn flush_window(&mut self, out: &mut impl FnMut(&[u8])) {
        if self.unp_ptr < self.wr_ptr {
            out(&self.window[self.wr_ptr..self.win_size]);
            out(&self.window[..self.unp_ptr]);
        } else if self.unp_ptr > self.wr_ptr {
            out(&self.window[self.wr_ptr..self.unp_ptr]);
        }
        self.wr_ptr = self.unp_ptr;
    }

    fn decode_audio(&mut self, delta: i32) -> u8 {
        let ch_idx = self.cur_channel;
        let v = &mut self.aud_v[ch_idx];
        v.byte_count = v.byte_count.wrapping_add(1);
        v.d4 = v.d3;
        v.d3 = v.d2;
        v.d2 = v.last_delta - v.d1;
        v.d1 = v.last_delta;
        let pch = ((8 * v.last_char
            + v.k1 * v.d1
            + v.k2 * v.d2
            + v.k3 * v.d3
            + v.k4 * v.d4
            + v.k5 * self.channel_delta)
            >> 3)
            & 0xFF;
        let ch = (pch.wrapping_sub(delta)) & 0xFF;
        let d = ((delta as i8) as i32) * 8;

        v.dif[0] += d.unsigned_abs();
        v.dif[1] += (d - v.d1).unsigned_abs();
        v.dif[2] += (d + v.d1).unsigned_abs();
        v.dif[3] += (d - v.d2).unsigned_abs();
        v.dif[4] += (d + v.d2).unsigned_abs();
        v.dif[5] += (d - v.d3).unsigned_abs();
        v.dif[6] += (d + v.d3).unsigned_abs();
        v.dif[7] += (d - v.d4).unsigned_abs();
        v.dif[8] += (d + v.d4).unsigned_abs();
        v.dif[9] += (d - self.channel_delta).unsigned_abs();
        v.dif[10] += (d + self.channel_delta).unsigned_abs();

        let last_delta = (ch.wrapping_sub(v.last_char)) as i8 as i32;
        v.last_delta = last_delta;
        self.channel_delta = last_delta;
        v.last_char = ch;

        if (v.byte_count & 0x1F) == 0 {
            let mut min_dif = v.dif[0];
            let mut num_min = 0usize;
            v.dif[0] = 0;
            for i in 1..11 {
                if v.dif[i] < min_dif {
                    min_dif = v.dif[i];
                    num_min = i;
                }
                v.dif[i] = 0;
            }
            match num_min {
                1 if v.k1 >= -16 => v.k1 -= 1,
                2 if v.k1 < 16 => v.k1 += 1,
                3 if v.k2 >= -16 => v.k2 -= 1,
                4 if v.k2 < 16 => v.k2 += 1,
                5 if v.k3 >= -16 => v.k3 -= 1,
                6 if v.k3 < 16 => v.k3 += 1,
                7 if v.k4 >= -16 => v.k4 -= 1,
                8 if v.k4 < 16 => v.k4 += 1,
                9 if v.k5 >= -16 => v.k5 -= 1,
                10 if v.k5 < 16 => v.k5 += 1,
                _ => {}
            }
        }
        ch as u8
    }

    fn read_tables20(&mut self, inp: &mut BitInput<'_>) -> Result<(), &'static str> {
        let bit_field = inp.getbits();
        self.audio_block = (bit_field & 0x8000) != 0;
        if (bit_field & 0x4000) == 0 {
            self.old_table.fill(0);
        }
        inp.addbits(2);

        let table_size = if self.audio_block {
            self.channels = (((bit_field >> 12) & 3) + 1) as usize;
            if self.cur_channel >= self.channels {
                self.cur_channel = 0;
            }
            inp.addbits(2);
            MC20 * self.channels
        } else {
            NC20 + DC20 + RC20
        };

        let mut bit_length = [0u8; BC20];
        for slot in &mut bit_length {
            *slot = (inp.getbits() >> 12) as u8;
            inp.addbits(4);
        }
        make_decode_tables(&bit_length, &mut self.bd, BC20);

        let mut table = [0u8; MC20 * 4];
        let mut i = 0usize;
        while i < table_size {
            if inp.in_addr > inp.end() {
                return Err("Tabla Huffman RAR2 truncada");
            }
            let number = decode_number(inp, &self.bd);
            if number < 16 {
                table[i] = (number as u8 + self.old_table[i]) & 0xF;
                i += 1;
            } else if number == 16 {
                let mut n = ((inp.getbits() >> 14) + 3) as usize;
                inp.addbits(2);
                if i == 0 {
                    return Err("Código repeat inválido al inicio de tabla RAR2");
                }
                while n > 0 && i < table_size {
                    table[i] = table[i - 1];
                    i += 1;
                    n -= 1;
                }
            } else {
                let mut n = if number == 17 {
                    let v = ((inp.getbits() >> 13) + 3) as usize;
                    inp.addbits(3);
                    v
                } else {
                    let v = ((inp.getbits() >> 9) + 11) as usize;
                    inp.addbits(7);
                    v
                };
                while n > 0 && i < table_size {
                    table[i] = 0;
                    i += 1;
                    n -= 1;
                }
            }
        }
        self.tables_read = true;
        if self.audio_block {
            for ch in 0..self.channels {
                make_decode_tables(&table[ch * MC20..(ch + 1) * MC20], &mut self.md[ch], MC20);
            }
        } else {
            make_decode_tables(&table[..NC20], &mut self.ld, NC20);
            make_decode_tables(&table[NC20..NC20 + DC20], &mut self.dd, DC20);
            make_decode_tables(&table[NC20 + DC20..NC20 + DC20 + RC20], &mut self.rd, RC20);
        }
        self.old_table[..table_size].copy_from_slice(&table[..table_size]);
        Ok(())
    }

    pub fn unpack_entry(
        &mut self,
        mut inp: &mut BitInput<'_>,
        unpacked_size: u64,
        solid: bool,
        mut out: impl FnMut(&[u8]),
    ) -> Result<(), &'static str> {
        if !solid {
            self.old_dist = [0; 4];
            self.old_dist_ptr = 0;
            self.last_dist = 0;
            self.last_length = 0;
            self.tables_read = false;
            self.audio_block = false;
            self.channel_delta = 0;
            self.cur_channel = 0;
            self.channels = 1;
            self.aud_v = std::array::from_fn(|_| AudioVars::default());
            self.old_table.fill(0);
            self.unp_ptr = 0;
            self.wr_ptr = 0;
            self.prev_ptr = 0;
            self.first_win_done = false;
        }
        self.dest_unp_size = (unpacked_size as i64) - 1;
        if unpacked_size == 0 {
            return Ok(());
        }

        if !solid || !self.tables_read {
            self.read_tables20(&mut inp)?;
        }

        while self.dest_unp_size >= 0 {
            self.unp_ptr &= self.win_mask;
            self.first_win_done |= self.prev_ptr > self.unp_ptr;
            self.prev_ptr = self.unp_ptr;

            if ((self.wr_ptr.wrapping_sub(self.unp_ptr)) & self.win_mask) < 270
                && self.wr_ptr != self.unp_ptr
            {
                crate::limits::check_time()?;
                self.flush_window(&mut out);
            }
            if inp.in_addr > inp.end() {
                break;
            }

            if self.audio_block {
                let num = decode_number(&mut inp, &self.md[self.cur_channel]);
                if num == 256 {
                    self.read_tables20(&mut inp)?;
                    continue;
                }
                let b = self.decode_audio(num as i32);
                self.window[self.unp_ptr] = b;
                self.unp_ptr += 1;
                self.cur_channel += 1;
                if self.cur_channel == self.channels {
                    self.cur_channel = 0;
                }
                self.dest_unp_size -= 1;
                continue;
            }

            let number = decode_number(&mut inp, &self.ld);
            if number < 256 {
                self.window[self.unp_ptr] = number as u8;
                self.unp_ptr += 1;
                self.dest_unp_size -= 1;
                continue;
            }
            if number > 269 {
                let idx = number - 270;
                if idx >= L_DECODE.len() {
                    break;
                }
                let mut length = L_DECODE[idx] + 3;
                let bits = L_BITS[idx];
                if bits > 0 {
                    length += (inp.getbits() >> (16 - bits)) as usize;
                    inp.addbits(bits);
                }
                let dist_num = decode_number(&mut inp, &self.dd).min(DC20 - 1);
                let mut distance = D_DECODE[dist_num] + 1;
                let db = D_BITS[dist_num];
                if db > 0 {
                    distance += (inp.getbits() >> (16 - db)) as usize;
                    inp.addbits(db);
                }
                if distance >= 0x2000 {
                    length += 1;
                    if distance >= 0x40000 {
                        length += 1;
                    }
                }
                self.copy_string(length, distance);
                continue;
            }
            if number == 269 {
                self.read_tables20(&mut inp)?;
                continue;
            }
            if number == 256 {
                self.copy_string(self.last_length, self.last_dist);
                continue;
            }
            if number < 261 {
                let distance = self.old_dist[(self.old_dist_ptr.wrapping_sub(number - 256)) & 3];
                let len_num = decode_number(&mut inp, &self.rd).min(L_DECODE.len() - 1);
                let mut length = L_DECODE[len_num] + 2;
                let bits = L_BITS[len_num];
                if bits > 0 {
                    length += (inp.getbits() >> (16 - bits)) as usize;
                    inp.addbits(bits);
                }
                if distance >= 0x101 {
                    length += 1;
                    if distance >= 0x2000 {
                        length += 1;
                        if distance >= 0x40000 {
                            length += 1;
                        }
                    }
                }
                self.copy_string(length, distance);
                continue;
            }
            // 261..270
            let idx = number - 261;
            let mut distance = SD_DECODE[idx] + 1;
            let bits = SD_BITS[idx];
            if bits > 0 {
                distance += (inp.getbits() >> (16 - bits)) as usize;
                inp.addbits(bits);
            }
            self.copy_string(2, distance);
        }
        self.flush_window(&mut out);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpack20_empty_entry_returns_ok() {
        let mut u = Unpacker20::new(0x10000);
        let mut out = Vec::new();
        u.unpack_entry(&mut BitInput::new(&[]), 0, false, |c| {
            out.extend_from_slice(c)
        })
        .unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn unpack20_decode_audio_updates_state() {
        let mut u = Unpacker20::new(0x10000);
        u.channels = 1;
        u.cur_channel = 0;
        let b1 = u.decode_audio(0);
        let b2 = u.decode_audio(5);
        assert_eq!(b1, 0);
        assert_eq!(b2, 251);
        assert_eq!(u.aud_v[0].byte_count, 2);
    }
}
