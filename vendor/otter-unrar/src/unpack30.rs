// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Port de `unpack30.cpp` (UnRAR 7.2.4): descompresor LZ de RAR 3.0 (v29).
// Incluye los seis filtros estándar reconocidos por UnRAR 7.2.4.

mod vm;

use std::collections::VecDeque;

use crate::bit_input::BitInput;
use crate::crc32::crc32;
use crate::ppmd::ModelPpm;
use crate::unpack50::{decode_number, make_decode_tables, DecodeTable};

const NC30: usize = 299;
const DC30: usize = 60;
const LDC30: usize = 17;
const RC30: usize = 28;
const BC30: usize = 20;
const HUFF_TABLE_SIZE30: usize = NC30 + DC30 + RC30 + LDC30;
const LOW_DIST_REP_COUNT: usize = 16;
const MAX_FILTERS30: usize = 8192;
const FILTER_BLOCK_LIMIT30: usize = 0x40000;

const FILTER_NONE: u8 = 255;
const FILTER_E8: u8 = 0;
const FILTER_E8E9: u8 = 1;
const FILTER_ITANIUM: u8 = 2;
const FILTER_DELTA: u8 = 3;
const FILTER_RGB: u8 = 4;
const FILTER_AUDIO: u8 = 5;

#[derive(Clone)]
struct UnpackFilter30 {
    filter_type: u8,
    index: usize,
    regs: [u32; 7],
    params: Vec<u8>,
    block_start: u64,
    block_length: usize,
    channels: usize,
    pos_r: usize,
    width: usize,
}

const L_DECODE: [usize; 28] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40, 48, 56, 64, 80, 96, 112, 128,
    160, 192, 224,
];
const L_BITS: [usize; 28] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5,
];
const SD_DECODE: [usize; 8] = [0, 4, 8, 16, 32, 64, 128, 192];
const SD_BITS: [usize; 8] = [2, 2, 3, 4, 5, 6, 6, 6];
const D_BIT_LENGTH_COUNTS: [usize; 19] =
    [4, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 14, 0, 12];

fn build_dist_tables() -> ([usize; DC30], [usize; DC30]) {
    let mut ddecode = [0usize; DC30];
    let mut dbits = [0usize; DC30];
    let mut dist = 0usize;
    let mut slot = 0usize;
    for (bit_len, &count) in D_BIT_LENGTH_COUNTS.iter().enumerate() {
        for _ in 0..count {
            ddecode[slot] = dist;
            dbits[slot] = bit_len;
            slot += 1;
            dist += 1usize << bit_len;
        }
    }
    (ddecode, dbits)
}

fn read_filter_bits(inp: &mut BitInput<'_>, count: usize) -> Result<u32, &'static str> {
    let value = inp.getbits() >> (16 - count);
    inp.addbits(count);
    if inp.in_addr > inp.end() || (inp.in_addr == inp.end() && inp.in_bit != 0) {
        return Err("Código de filtro RAR3 truncado");
    }
    Ok(value)
}

fn vm_read_data(inp: &mut BitInput<'_>) -> Result<u32, &'static str> {
    match read_filter_bits(inp, 2)? {
        0 => read_filter_bits(inp, 4),
        1 => {
            let high = read_filter_bits(inp, 4)?;
            if high == 0 {
                Ok(0xffff_ff00 | read_filter_bits(inp, 8)?)
            } else {
                Ok((high << 4) | read_filter_bits(inp, 4)?)
            }
        }
        2 => read_filter_bits(inp, 16),
        _ => Ok((read_filter_bits(inp, 16)? << 16) | read_filter_bits(inp, 16)?),
    }
}

fn standard_filter_type(code: &[u8]) -> u8 {
    if code.is_empty() || code[1..].iter().fold(0u8, |sum, b| sum ^ b) != code[0] {
        return FILTER_NONE;
    }
    match (code.len(), crc32(code)) {
        (53, 0xad57_6887) => FILTER_E8,
        (57, 0x3cd7_e57e) => FILTER_E8E9,
        (120, 0x3769_893f) => FILTER_ITANIUM,
        (29, 0x0e06_077d) => FILTER_DELTA,
        (149, 0x1c2c_5dc8) => FILTER_RGB,
        (216, 0xbc85_e701) => FILTER_AUDIO,
        _ => FILTER_NONE,
    }
}

fn read_vm_code(
    mut byte: impl FnMut() -> Result<u8, &'static str>,
) -> Result<(u8, Vec<u8>), &'static str> {
    let first = byte()?;
    let length = match (first & 7) as usize + 1 {
        7 => byte()? as usize + 7,
        8 => u16::from_be_bytes([byte()?, byte()?]) as usize,
        size => size,
    };
    if length == 0 {
        return Err("Longitud de código VM RAR3 inválida");
    }
    let code = (0..length).map(|_| byte()).collect::<Result<Vec<_>, _>>()?;
    Ok((first, code))
}

fn vm_get_bits(data: &[u8], bit_pos: usize, bit_count: usize) -> u32 {
    let mut out = 0u32;
    for bit in 0..bit_count {
        let pos = bit_pos + bit;
        if pos / 8 < data.len() {
            out |= (((data[pos / 8] >> (pos & 7)) & 1) as u32) << bit;
        }
    }
    out
}

fn vm_set_bits(data: &mut [u8], bit_pos: usize, bit_count: usize, value: u32) {
    for bit in 0..bit_count {
        let pos = bit_pos + bit;
        if pos / 8 >= data.len() {
            break;
        }
        let mask = 1u8 << (pos & 7);
        if (value >> bit) & 1 != 0 {
            data[pos / 8] |= mask;
        } else {
            data[pos / 8] &= !mask;
        }
    }
}

fn apply_filter30(
    src: &mut [u8],
    dst: &mut Vec<u8>,
    flt: &UnpackFilter30,
    file_offset: u64,
) -> Option<bool> {
    let data_size = src.len();
    match flt.filter_type {
        FILTER_E8 | FILTER_E8E9 => {
            if data_size < 4 || data_size > FILTER_BLOCK_LIMIT30 {
                return None;
            }
            let mut pos = 0usize;
            while pos + 4 < data_size {
                let opcode = src[pos];
                pos += 1;
                if opcode == 0xe8 || (flt.filter_type == FILTER_E8E9 && opcode == 0xe9) {
                    let offset = (pos as u32).wrapping_add(file_offset as u32);
                    let addr = u32::from_le_bytes(src[pos..pos + 4].try_into().unwrap());
                    if addr & 0x8000_0000 != 0 {
                        if addr.wrapping_add(offset) & 0x8000_0000 == 0 {
                            src[pos..pos + 4]
                                .copy_from_slice(&addr.wrapping_add(0x0100_0000).to_le_bytes());
                        }
                    } else if addr.wrapping_sub(0x0100_0000) & 0x8000_0000 != 0 {
                        src[pos..pos + 4].copy_from_slice(&addr.wrapping_sub(offset).to_le_bytes());
                    }
                    pos += 4;
                }
            }
            Some(false)
        }
        FILTER_ITANIUM => {
            if data_size < 21 || data_size > FILTER_BLOCK_LIMIT30 {
                return None;
            }
            let mut cur = 0usize;
            let mut file_offset = (file_offset as u32) >> 4;
            const MASKS: [u8; 16] = [4, 4, 6, 6, 0, 0, 7, 7, 4, 4, 0, 0, 4, 4, 0, 0];
            while cur < data_size - 21 {
                let byte = (src[cur] & 0x1f) as i32 - 0x10;
                if byte >= 0 {
                    let cmd_mask = MASKS[byte as usize];
                    for i in 0..3 {
                        if cmd_mask & (1 << i) != 0 {
                            let start = i * 41 + 5;
                            if vm_get_bits(&src[cur..], start + 37, 4) == 5 {
                                let offset = vm_get_bits(&src[cur..], start + 13, 20);
                                vm_set_bits(
                                    &mut src[cur..],
                                    start + 13,
                                    20,
                                    offset.wrapping_sub(file_offset) & 0x000f_ffff,
                                );
                            }
                        }
                    }
                }
                cur += 16;
                file_offset = file_offset.wrapping_add(1);
            }
            Some(false)
        }
        FILTER_DELTA => {
            let channels = flt.channels;
            if data_size > FILTER_BLOCK_LIMIT30 / 2 || channels == 0 || channels > 1024 {
                return None;
            }
            dst.clear();
            dst.resize(data_size, 0);
            let mut src_pos = 0usize;
            for channel in 0..channels {
                let mut prev = 0u8;
                let mut dest = channel;
                while dest < data_size {
                    prev = prev.wrapping_sub(src[src_pos]);
                    dst[dest] = prev;
                    src_pos += 1;
                    dest += channels;
                }
            }
            Some(true)
        }
        FILTER_RGB => {
            let width = flt.width.checked_sub(3)?;
            if data_size < 3
                || data_size > FILTER_BLOCK_LIMIT30 / 2
                || width > data_size
                || flt.pos_r > 2
            {
                return None;
            }
            dst.clear();
            dst.resize(data_size, 0);
            let mut src_pos = 0usize;
            for channel in 0..3 {
                let mut prev = 0usize;
                let mut i = channel;
                while i < data_size {
                    let predicted = if i >= width + 3 {
                        let upper = dst[i - width] as i32;
                        let upper_left = dst[i - width - 3] as i32;
                        let p = prev as i32 + upper - upper_left;
                        let pa = p.abs_diff(prev as i32);
                        let pb = p.abs_diff(upper);
                        let pc = p.abs_diff(upper_left);
                        if pa <= pb && pa <= pc {
                            prev
                        } else if pb <= pc {
                            upper as usize
                        } else {
                            upper_left as usize
                        }
                    } else {
                        prev
                    };
                    prev = predicted.wrapping_sub(src[src_pos] as usize) & 0xff;
                    dst[i] = prev as u8;
                    src_pos += 1;
                    i += 3;
                }
            }
            for i in (flt.pos_r..data_size.saturating_sub(2)).step_by(3) {
                let green = dst[i + 1];
                dst[i] = dst[i].wrapping_add(green);
                dst[i + 2] = dst[i + 2].wrapping_add(green);
            }
            Some(true)
        }
        FILTER_AUDIO => {
            let channels = flt.channels;
            if data_size > FILTER_BLOCK_LIMIT30 / 2 || channels == 0 || channels > 128 {
                return None;
            }
            dst.clear();
            dst.resize(data_size, 0);
            let mut src_pos = 0usize;
            for channel in 0..channels {
                let mut prev_byte = 0i32;
                let mut prev_delta = 0i32;
                let mut dif = [0u64; 7];
                let (mut d1, mut d2) = (0i32, 0i32);
                let (mut k1, mut k2, mut k3) = (0i32, 0i32, 0i32);
                let mut byte_count = 0usize;
                let mut i = channel;
                while i < data_size {
                    let d3 = d2;
                    d2 = prev_delta - d1;
                    d1 = prev_delta;
                    let predicted = (8 * prev_byte + k1 * d1 + k2 * d2 + k3 * d3) >> 3;
                    let cur_byte = src[src_pos];
                    let decoded = ((predicted & 0xff) - cur_byte as i32) as u8;
                    dst[i] = decoded;
                    prev_delta = decoded.wrapping_sub(prev_byte as u8) as i8 as i32;
                    prev_byte = decoded as i32;
                    let d = cur_byte as i8 as i32 * 8;
                    let terms = [d, d - d1, d + d1, d - d2, d + d2, d - d3, d + d3];
                    for j in 0..7 {
                        dif[j] += terms[j].unsigned_abs() as u64;
                    }
                    if byte_count & 0x1f == 0 {
                        let mut best = 0usize;
                        for j in 1..7 {
                            if dif[j] < dif[best] {
                                best = j;
                            }
                        }
                        dif.fill(0);
                        match best {
                            1 => k1 = (k1 - 1).max(-17),
                            2 => k1 = (k1 + 1).min(16),
                            3 => k2 = (k2 - 1).max(-17),
                            4 => k2 = (k2 + 1).min(16),
                            5 => k3 = (k3 - 1).max(-17),
                            6 => k3 = (k3 + 1).min(16),
                            _ => {}
                        }
                    }
                    src_pos += 1;
                    i += channels;
                    byte_count += 1;
                }
            }
            Some(true)
        }
        _ => None,
    }
}

#[derive(Default, Clone)]
struct BlockTables30 {
    ld: DecodeTable,
    dd: DecodeTable,
    ldd: DecodeTable,
    rd: DecodeTable,
    bd: DecodeTable,
}

pub struct Unpacker30 {
    window: Vec<u8>,
    win_mask: usize,
    pub(crate) win_size: usize,
    unp_ptr: usize,
    wr_ptr: usize,
    prev_ptr: usize,
    first_win_done: bool,
    old_dist: [usize; 4],
    last_length: usize,
    prev_low_dist: usize,
    low_dist_rep_count: usize,
    old_table: [u8; HUFF_TABLE_SIZE30],
    tables: BlockTables30,
    tables_read: bool,
    filters: VecDeque<UnpackFilter30>,
    filter_types: Vec<u8>,
    programs: Vec<Option<vm::Program>>,
    invocations: Vec<u32>,
    vm_budget: usize,
    vm: vm::Machine,
    vm_bytes: usize,
    raw_position: u64,
    old_filter_lengths: Vec<usize>,
    last_filter: usize,
    filter_src: Vec<u8>,
    filter_dst: Vec<u8>,
    is_ppm: bool,
    ppm_esc_char: u8,
    ppm: ModelPpm,
    written_file_size: u64,
    dest_unp_size: u64,
}

impl Unpacker30 {
    pub fn window_size(win_size: usize) -> usize {
        win_size.max(FILTER_BLOCK_LIMIT30 + 288).next_power_of_two()
    }

    pub fn new(win_size: usize) -> Self {
        let ws = Self::window_size(win_size);
        Self {
            window: vec![0u8; ws],
            win_mask: ws - 1,
            win_size: ws,
            unp_ptr: 0,
            wr_ptr: 0,
            prev_ptr: 0,
            first_win_done: false,
            old_dist: [usize::MAX; 4],
            last_length: 0,
            prev_low_dist: 0,
            low_dist_rep_count: 0,
            old_table: [0u8; HUFF_TABLE_SIZE30],
            tables: BlockTables30::default(),
            tables_read: false,
            filters: VecDeque::new(),
            filter_types: Vec::new(),
            programs: Vec::new(),
            invocations: Vec::new(),
            vm_budget: 0,
            vm: vm::Machine::default(),
            vm_bytes: 0,
            raw_position: 0,
            old_filter_lengths: Vec::new(),
            last_filter: 0,
            filter_src: Vec::new(),
            filter_dst: Vec::new(),
            is_ppm: false,
            ppm_esc_char: 2,
            ppm: ModelPpm::default(),
            written_file_size: 0,
            dest_unp_size: 0,
        }
    }

    #[inline]
    fn insert_old_dist(&mut self, distance: usize) {
        self.old_dist[3] = self.old_dist[2];
        self.old_dist[2] = self.old_dist[1];
        self.old_dist[1] = self.old_dist[0];
        self.old_dist[0] = distance;
    }

    #[inline]
    fn copy_string(&mut self, mut length: usize, distance: usize) {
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
        if self.unp_ptr + length <= self.win_size && src_ptr + length <= self.win_size {
            if distance == 1 {
                let value = self.window[src_ptr];
                self.window[self.unp_ptr..self.unp_ptr + length].fill(value);
                self.unp_ptr = (self.unp_ptr + length) & self.win_mask;
                return;
            } else if distance >= length {
                self.window
                    .copy_within(src_ptr..src_ptr + length, self.unp_ptr);
                self.unp_ptr = (self.unp_ptr + length) & self.win_mask;
                return;
            }
        }
        self.unp_ptr = crate::unpack50::copy_wrapped(
            &mut self.window, self.unp_ptr, src_ptr, distance, length,
        );
    }

    fn add_filter(&mut self, flags: u8, code: &[u8]) -> Result<(), &'static str> {
        let mut inp = BitInput::new(code);
        let index = if flags & 0x80 != 0 {
            match vm_read_data(&mut inp)? {
                0 => {
                    if !self.filters.is_empty() {
                        return Err("Reinicio RarVM con filtros pendientes");
                    }
                    self.filter_types.clear();
                    self.programs.clear();
                    self.invocations.clear();
                    self.vm_bytes = 0;
                    self.old_filter_lengths.clear();
                    0
                }
                value => (value - 1) as usize,
            }
        } else {
            self.last_filter
        };
        if index > self.filter_types.len()
            || index >= MAX_FILTERS30
            || self.filters.len() >= MAX_FILTERS30
        {
            return Err("Índice o número de filtros RAR3 inválido");
        }

        let mut offset = vm_read_data(&mut inp)?;
        if flags & 0x40 != 0 {
            offset = offset.wrapping_add(258);
        }
        if offset as usize >= self.win_size {
            return Err("Posición de filtro RAR3 fuera de la ventana");
        }
        let length = if flags & 0x20 != 0 {
            vm_read_data(&mut inp)? as usize
        } else {
            self.old_filter_lengths.get(index).copied().unwrap_or(0)
        };
        if length == 0 || length > FILTER_BLOCK_LIMIT30 {
            return Err("Tamaño de filtro RAR3 inválido");
        }

        let mut regs = [0u32; 7];
        regs[3] = vm::GLOBAL as u32;
        regs[4] = length as u32;
        regs[5] = self.invocations.get(index).copied().unwrap_or(0);
        if flags & 0x10 != 0 {
            let mask = read_filter_bits(&mut inp, 7)?;
            for (i, register) in regs.iter_mut().enumerate() {
                if mask & (1 << i) != 0 {
                    *register = vm_read_data(&mut inp)?;
                }
            }
        }

        let filter_type = if let Some(&filter_type) = self.filter_types.get(index) {
            self.old_filter_lengths[index] = length;
            filter_type
        } else {
            let size = vm_read_data(&mut inp)? as usize;
            if size == 0 || size > code.len().saturating_sub(inp.in_addr) {
                return Err("Programa RarVM truncado");
            }
            let program = (0..size)
                .map(|_| read_filter_bits(&mut inp, 8).map(|b| b as u8))
                .collect::<Result<Vec<_>, _>>()?;
            let filter_type = standard_filter_type(&program);
            let custom = if filter_type == FILTER_NONE {
                self.vm_bytes += size;
                if self.vm_bytes > 1024 * 1024 {
                    return Err("Demasiados programas RarVM");
                }
                Some(vm::Program::parse(&program)?)
            } else {
                None
            };
            self.programs.push(custom);
            self.invocations.push(0);
            self.filter_types.push(filter_type);
            self.old_filter_lengths.push(length);
            filter_type
        };

        if filter_type != FILTER_NONE && regs[4] as usize != length {
            return Err("Tamaño de filtro estándar inválido");
        }
        self.invocations[index] = self.invocations[index].wrapping_add(1);
        let mut params = Vec::new();
        if flags & 8 != 0 {
            let size = vm_read_data(&mut inp)? as usize;
            if size > vm::MAX_DATA {
                return Err("Parámetros RarVM demasiado grandes");
            }
            for _ in 0..size {
                params.push(read_filter_bits(&mut inp, 8)? as u8);
            }
        }
        let pending = (self.unp_ptr.wrapping_sub(self.wr_ptr)) & self.win_mask;
        let start = self.raw_position + pending as u64 + u64::from(offset);
        if let Some(previous) = self.filters.back() {
            let same_block = start == previous.block_start;
            if !same_block && start < previous.block_start + previous.block_length as u64 {
                return Err("Filtros RAR3 superpuestos");
            }
        }
        self.filters.push_back(UnpackFilter30 {
            filter_type,
            index,
            regs,
            params,
            block_start: start,
            block_length: length,
            channels: regs[0] as usize,
            width: regs[0] as usize,
            pos_r: regs[1] as usize,
        });
        self.last_filter = index;
        Ok(())
    }

    fn flush_window(&mut self, out: &mut impl FnMut(&[u8])) -> Result<(), &'static str> {
        let mut available = self.unp_ptr.wrapping_sub(self.wr_ptr) & self.win_mask;

        while available > 0 {
            let filter = self.filters.front();
            let plain = match filter {
                Some(filter) => filter
                    .block_start
                    .checked_sub(self.raw_position)
                    .ok_or("Solapamiento de filtros RAR3")?
                    .min(available as u64) as usize,
                None => available,
            };
            if plain > 0 {
                if plain as u64 > self.dest_unp_size - self.written_file_size {
                    return Err("Exceso de salida RAR3");
                }
                self.raw_position += plain as u64;
                let first = plain.min(self.win_size - self.wr_ptr);
                out(&self.window[self.wr_ptr..self.wr_ptr + first]);
                if first < plain {
                    out(&self.window[..plain - first]);
                }
                self.wr_ptr = (self.wr_ptr + plain) & self.win_mask;
                self.written_file_size += plain as u64;
                available -= plain;
                continue;
            }

            let length = filter.unwrap().block_length;
            if length > available {
                break;
            }
            let first = length.min(self.win_size - self.wr_ptr);
            self.filter_src.clear();
            self.filter_src
                .extend_from_slice(&self.window[self.wr_ptr..self.wr_ptr + first]);
            self.filter_src
                .extend_from_slice(&self.window[..length - first]);
            while self
                .filters
                .front()
                .is_some_and(|f| f.block_start == self.raw_position)
            {
                let filter = self.filters.pop_front().unwrap();
                if filter.block_length != self.filter_src.len() {
                    return Err("Longitud de filtro encadenado incorrecta");
                }
                if let Some(program) = &mut self.programs[filter.index] {
                    program.execute(
                        &mut self.vm,
                        &mut self.filter_src,
                        filter.regs,
                        self.written_file_size,
                        &filter.params,
                        &mut self.vm_budget,
                    )?;
                    continue;
                }
                let swapped = apply_filter30(
                    &mut self.filter_src,
                    &mut self.filter_dst,
                    &filter,
                    self.written_file_size,
                )
                .ok_or("Parámetros de filtro RAR3 inválidos")?;
                if swapped {
                    std::mem::swap(&mut self.filter_src, &mut self.filter_dst);
                }
            }
            if self.filter_src.len() as u64 > self.dest_unp_size - self.written_file_size {
                return Err("Exceso de salida de filtro RAR3");
            }
            self.raw_position += length as u64;
            out(&self.filter_src);
            self.wr_ptr = (self.wr_ptr + length) & self.win_mask;
            self.written_file_size += self.filter_src.len() as u64;
            available -= length;
        }
        Ok(())
    }

    fn read_tables30(&mut self, inp: &mut BitInput<'_>) -> Result<(), &'static str> {
        inp.align_to_byte();
        if inp.in_addr >= inp.end() {
            return Err("EOF inesperado leyendo tablas Huffman RAR3");
        }
        let bit_field = inp.getbits();
        if (bit_field & 0x8000) != 0 {
            self.is_ppm = true;
            if !self.ppm.decode_init(inp, &mut self.ppm_esc_char) {
                return Err("Fallo inicializando bloque PPMd RAR3");
            }
            self.tables_read = false;
            return Ok(());
        }
        self.is_ppm = false;
        self.prev_low_dist = 0;
        self.low_dist_rep_count = 0;
        if (bit_field & 0x4000) == 0 {
            self.old_table.fill(0);
        }
        inp.addbits(2);

        let mut bit_length = [0u8; BC30];
        let mut i = 0usize;
        while i < BC30 {
            let len = (inp.getbits() >> 12) as u8;
            inp.addbits(4);
            if len == 15 {
                let mut zero_count = (inp.getbits() >> 12) as usize;
                inp.addbits(4);
                if zero_count == 0 {
                    bit_length[i] = 15;
                    i += 1;
                } else {
                    zero_count += 2;
                    while zero_count > 0 && i < BC30 {
                        bit_length[i] = 0;
                        i += 1;
                        zero_count -= 1;
                    }
                }
            } else {
                bit_length[i] = len;
                i += 1;
            }
        }
        make_decode_tables(&bit_length, &mut self.tables.bd, BC30);

        let mut table = [0u8; HUFF_TABLE_SIZE30];
        let mut i = 0usize;
        while i < HUFF_TABLE_SIZE30 {
            if inp.in_addr > inp.end() {
                return Err("Tabla Huffman RAR3 truncada");
            }
            let number = decode_number(inp, &self.tables.bd);
            if number < 16 {
                table[i] = (number as u8 + self.old_table[i]) & 0xF;
                i += 1;
            } else if number < 18 {
                let mut n = if number == 16 {
                    let v = (inp.getbits() >> 13) as usize + 3;
                    inp.addbits(3);
                    v
                } else {
                    let v = (inp.getbits() >> 9) as usize + 11;
                    inp.addbits(7);
                    v
                };
                if i == 0 {
                    return Err("Código repeat inválido al inicio de tabla RAR3");
                }
                while n > 0 && i < HUFF_TABLE_SIZE30 {
                    table[i] = table[i - 1];
                    i += 1;
                    n -= 1;
                }
            } else {
                let mut n = if number == 18 {
                    let v = (inp.getbits() >> 13) as usize + 3;
                    inp.addbits(3);
                    v
                } else {
                    let v = (inp.getbits() >> 9) as usize + 11;
                    inp.addbits(7);
                    v
                };
                while n > 0 && i < HUFF_TABLE_SIZE30 {
                    table[i] = 0;
                    i += 1;
                    n -= 1;
                }
            }
        }

        self.tables_read = true;
        make_decode_tables(&table[..NC30], &mut self.tables.ld, NC30);
        make_decode_tables(&table[NC30..NC30 + DC30], &mut self.tables.dd, DC30);
        make_decode_tables(
            &table[NC30 + DC30..NC30 + DC30 + LDC30],
            &mut self.tables.ldd,
            LDC30,
        );
        make_decode_tables(
            &table[NC30 + DC30 + LDC30..NC30 + DC30 + LDC30 + RC30],
            &mut self.tables.rd,
            RC30,
        );
        self.old_table = table;
        Ok(())
    }

    pub fn unpack_entry(
        &mut self,
        mut inp: &mut BitInput<'_>,
        unpacked_size: u64,
        solid: bool,
        mut out: impl FnMut(&[u8]),
    ) -> Result<(), &'static str> {
        let (ddecode, dbits) = build_dist_tables();

        if !solid {
            self.old_dist = [usize::MAX; 4];
            self.last_length = 0;
            self.prev_low_dist = 0;
            self.low_dist_rep_count = 0;
            self.old_table.fill(0);
            self.tables = BlockTables30::default();
            self.tables_read = false;
            self.is_ppm = false;
            self.unp_ptr = 0;
            self.wr_ptr = 0;
            self.prev_ptr = 0;
            self.first_win_done = false;
            self.filter_types.clear();
            self.programs.clear();
            self.invocations.clear();
            self.vm_bytes = 0;
            self.old_filter_lengths.clear();
            self.last_filter = 0;
        }
        self.raw_position = 0;
        self.vm_budget = 25_000_000;
        self.filters.clear();
        self.written_file_size = 0;
        self.dest_unp_size = unpacked_size;

        if unpacked_size == 0 {
            return Ok(());
        }

        if !solid || !self.tables_read {
            self.read_tables30(&mut inp)?;
        }

        loop {
            self.unp_ptr &= self.win_mask;
            self.first_win_done |= self.prev_ptr > self.unp_ptr;
            self.prev_ptr = self.unp_ptr;

            if ((self.wr_ptr.wrapping_sub(self.unp_ptr)) & self.win_mask) <= 288
                && self.wr_ptr != self.unp_ptr
            {
                crate::limits::check_time()?;
                self.flush_window(&mut out)?;
            }
            if self.is_ppm {
                let Some(ch) = self.ppm.decode_char(&mut inp) else {
                    self.ppm.clean_up();
                    self.is_ppm = false;
                    break;
                };
                if ch == self.ppm_esc_char {
                    let Some(next) = self.ppm.decode_char(&mut inp) else {
                        self.ppm.clean_up();
                        self.is_ppm = false;
                        break;
                    };
                    match next {
                        0 => {
                            self.read_tables30(&mut inp)?;
                            continue;
                        }
                        2 => break,
                        3 => {
                            let (flags, code) = read_vm_code(|| {
                                self.ppm
                                    .decode_char(&mut inp)
                                    .ok_or("Filtro PPMd RAR3 truncado")
                            })?;
                            self.add_filter(flags, &code)?;
                            continue;
                        }
                        4 => {
                            let mut distance = 0usize;
                            let mut length = 0usize;
                            let mut failed = false;
                            for i in 0..4 {
                                let Some(b) = self.ppm.decode_char(&mut inp) else {
                                    failed = true;
                                    break;
                                };
                                if i == 3 {
                                    length = b as usize;
                                } else {
                                    distance = (distance << 8) | (b as usize);
                                }
                            }
                            if failed {
                                self.ppm.clean_up();
                                self.is_ppm = false;
                                break;
                            }
                            self.copy_string(length + 32, distance + 2);
                            continue;
                        }
                        5 => {
                            let Some(len) = self.ppm.decode_char(&mut inp) else {
                                self.ppm.clean_up();
                                self.is_ppm = false;
                                break;
                            };
                            self.copy_string((len as usize) + 4, 1);
                            continue;
                        }
                        _ => {} // next == 1: emitir esc_char literal
                    }
                }
                self.window[self.unp_ptr] = ch;
                self.unp_ptr = (self.unp_ptr + 1) & self.win_mask;
                continue;
            }
            if inp.in_addr > inp.end() {
                break;
            }

            let number = decode_number(&mut inp, &self.tables.ld);
            if number < 256 {
                self.window[self.unp_ptr] = number as u8;
                self.unp_ptr = (self.unp_ptr + 1) & self.win_mask;
                continue;
            }
            if number >= 271 {
                let idx = number - 271;
                if idx >= L_DECODE.len() {
                    break;
                }
                let mut length = L_DECODE[idx] + 3;
                let bits = L_BITS[idx];
                if bits > 0 {
                    length += (inp.getbits() >> (16 - bits)) as usize;
                    inp.addbits(bits);
                }
                let dist_number = decode_number(&mut inp, &self.tables.dd);
                let mut distance = ddecode[dist_number.min(DC30 - 1)] + 1;
                let db = dbits[dist_number.min(DC30 - 1)];
                if db > 0 {
                    if dist_number > 9 {
                        if db > 4 {
                            distance += ((inp.getbits() >> (20 - db)) as usize) << 4;
                            inp.addbits(db - 4);
                        }
                        if self.low_dist_rep_count > 0 {
                            self.low_dist_rep_count -= 1;
                            distance += self.prev_low_dist;
                        } else {
                            let low_dist = decode_number(&mut inp, &self.tables.ldd);
                            if low_dist == 16 {
                                self.low_dist_rep_count = LOW_DIST_REP_COUNT - 1;
                                distance += self.prev_low_dist;
                            } else {
                                distance += low_dist;
                                self.prev_low_dist = low_dist;
                            }
                        }
                    } else {
                        distance += (inp.getbits() >> (16 - db)) as usize;
                        inp.addbits(db);
                    }
                }
                if distance >= 0x2000 {
                    length += 1;
                    if distance >= 0x40000 {
                        length += 1;
                    }
                }
                self.insert_old_dist(distance);
                self.last_length = length;
                self.copy_string(length, distance);
                continue;
            }
            if number == 256 {
                if inp.getbits() & 0x8000 != 0 {
                    inp.addbits(1);
                    self.read_tables30(&mut inp)?;
                    continue;
                }
                self.tables_read = inp.getbits() & 0x4000 == 0;
                inp.addbits(2);
                break;
            }
            if number == 257 {
                let (flags, code) =
                    read_vm_code(|| read_filter_bits(&mut inp, 8).map(|b| b as u8))?;
                self.add_filter(flags, &code)?;
                continue;
            }
            if number == 258 {
                if self.last_length != 0 {
                    let d = self.old_dist[0];
                    self.copy_string(self.last_length, d);
                }
                continue;
            }
            if number < 263 {
                let dist_num = number - 259;
                let distance = self.old_dist[dist_num];
                for i in (1..=dist_num).rev() {
                    self.old_dist[i] = self.old_dist[i - 1];
                }
                self.old_dist[0] = distance;
                let len_num = decode_number(&mut inp, &self.tables.rd).min(L_DECODE.len() - 1);
                let mut length = L_DECODE[len_num] + 2;
                let bits = L_BITS[len_num];
                if bits > 0 {
                    length += (inp.getbits() >> (16 - bits)) as usize;
                    inp.addbits(bits);
                }
                self.last_length = length;
                self.copy_string(length, distance);
                continue;
            }
            // 263..271
            let idx = number - 263;
            let mut distance = SD_DECODE[idx] + 1;
            let bits = SD_BITS[idx];
            if bits > 0 {
                distance += (inp.getbits() >> (16 - bits)) as usize;
                inp.addbits(bits);
            }
            self.insert_old_dist(distance);
            self.last_length = 2;
            self.copy_string(2, distance);
        }

        self.flush_window(&mut out)?;
        if !self.filters.is_empty() || self.written_file_size != self.dest_unp_size {
            return Err("Salida o filtro RAR3 truncado");
        }
        Ok(())
    }
}

#[cfg(test)]
mod filter_tests {
    use super::*;

    #[test]
    fn overlapping_copies_at_dictionary_boundary() {
        let mut decoder = Unpacker30::new(0x80000);
        let size = decoder.win_size;
        decoder.first_win_done = true;
        for start in [1, 1024, size - 17] {
            for distance in [1, 2, 9, 17, 211, size - 10, size] {
                let mut expected: Vec<u8> = (0..size).map(|i| (i * 13 + i / 253) as u8).collect();
                decoder.window.copy_from_slice(&expected);
                decoder.unp_ptr = start;
                for i in 0..260 {
                    expected[(start + i) % size] = expected[(start + size + i - distance) % size];
                }
                decoder.copy_string(260, distance);
                assert_eq!(decoder.unp_ptr, (start + 260) % size);
                assert!(decoder.window == expected);
            }
        }
    }

    fn apply(kind: u8, mut data: Vec<u8>, offset: u64) -> Vec<u8> {
        let filter = UnpackFilter30 {
            filter_type: kind,
            index: 0,
            regs: [0; 7],
            params: Vec::new(),
            block_start: 0,
            block_length: data.len(),
            channels: 2,
            pos_r: 0,
            width: 6,
        };
        let mut dst = Vec::new();
        if apply_filter30(&mut data, &mut dst, &filter, offset).unwrap() {
            dst
        } else {
            data
        }
    }

    #[test]
    fn relative_addresses_depend_on_opcode_and_file_offset() {
        let data = vec![0xe8, 16, 0, 0, 0, 0xe9, 32, 0, 0, 0];
        assert_eq!(
            apply(FILTER_E8, data.clone(), 2),
            [0xe8, 13, 0, 0, 0, 0xe9, 32, 0, 0, 0]
        );
        assert_eq!(
            apply(FILTER_E8E9, data, 2),
            [0xe8, 13, 0, 0, 0, 0xe9, 24, 0, 0, 0]
        );
    }

    #[test]
    fn itanium_uses_current_bundle() {
        let mut data = vec![0; 48];
        data[16] = 0x10;
        let slot = 2 * 41 + 5;
        vm_set_bits(&mut data[16..], slot + 37, 4, 5);
        vm_set_bits(&mut data[16..], slot + 13, 20, 12);
        let output = apply(FILTER_ITANIUM, data, 32);
        assert_eq!(vm_get_bits(&output[16..], slot + 13, 20), 9);
        assert_eq!(output[..16], [0; 16]);
    }

    #[test]
    fn interleaved_channels_and_rgb_prediction() {
        let residuals = vec![1, 2, 3, 4];
        assert_eq!(
            apply(FILTER_DELTA, residuals.clone(), 0),
            [255, 253, 253, 249]
        );
        assert_eq!(apply(FILTER_AUDIO, residuals, 0), [255, 253, 253, 249]);
        assert_eq!(apply(FILTER_RGB, vec![1, 2, 3], 0), [253, 254, 251]);
    }
}
