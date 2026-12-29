// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Port fiel de `unpack50.cpp`, `unpackinline.cpp` y `MakeDecodeTables` de `unpack.cpp`
// (UnRAR 7.2.4) para descompresión RAR 5.0 y 7.0.

use crate::bit_input::BitInput;

const MAX_QUICK_DECODE_BITS: usize = 9;
const MAX_UNPACK_FILTERS: usize = 8192;
const MAX_FILTER_BLOCK_SIZE: usize = 0x40_0000;
const UNPACK_MAX_WRITE: usize = 0x40_0000;

const NC: usize = 306;
const DCB: usize = 64;
const DCX: usize = 80;
const LDC: usize = 16;
const RC: usize = 44;
const BC: usize = 20;
const HUFF_TABLE_SIZEB: usize = NC + DCB + RC + LDC;
const HUFF_TABLE_SIZEX: usize = NC + DCX + RC + LDC;
const LARGEST_TABLE_SIZE: usize = 306;
const MAX_INC_LZ_MATCH: usize = 0x1001 + 3;

const FILTER_DELTA: u8 = 0;
const FILTER_E8: u8 = 1;
const FILTER_E8E9: u8 = 2;
const FILTER_ARM: u8 = 3;
const FILTER_NONE: u8 = 255;

#[derive(Clone)]
pub(crate) struct DecodeTable {
    max_num: usize,
    decode_len: [u32; 16],
    decode_pos: [u32; 16],
    quick_bits: usize,
    // Símbolo en los bits altos, longitud en los cuatro bajos.
    // u16::MAX indica que se necesita el árbol completo.
    quick: [u16; 1 << MAX_QUICK_DECODE_BITS],
    decode_num: [u16; LARGEST_TABLE_SIZE],
}

impl Default for DecodeTable {
    fn default() -> Self {
        Self {
            max_num: 0,
            decode_len: [0; 16],
            decode_pos: [0; 16],
            quick_bits: 0,
            quick: [u16::MAX; 1 << MAX_QUICK_DECODE_BITS],
            decode_num: [0; LARGEST_TABLE_SIZE],
        }
    }
}

#[derive(Default, Clone)]
struct BlockTables {
    ld: DecodeTable,
    dd: DecodeTable,
    ldd: DecodeTable,
    rd: DecodeTable,
    bd: DecodeTable,
}

#[derive(Default, Clone)]
struct BlockHeader {
    block_size: i64,
    block_bit_size: usize,
    block_start: usize,
    last_block_in_file: bool,
    table_present: bool,
}

#[derive(Clone)]
struct UnpackFilter {
    filter_type: u8,
    channels: usize,
    next_window: bool,
    block_start: usize,
    block_length: usize,
}

pub(crate) fn make_decode_tables(length_table: &[u8], dec: &mut DecodeTable, size: usize) {
    dec.max_num = size;
    let mut length_count = [0u32; 16];
    for &len in &length_table[..size] {
        length_count[(len & 0xF) as usize] += 1;
    }
    length_count[0] = 0;
    dec.decode_num[..size].fill(0);
    dec.decode_pos[0] = 0;
    dec.decode_len[0] = 0;

    let mut upper_limit = 0u32;
    for i in 1..16 {
        upper_limit += length_count[i];
        let left_aligned = upper_limit << (16 - i);
        upper_limit *= 2;
        dec.decode_len[i] = left_aligned;
        dec.decode_pos[i] = dec.decode_pos[i - 1] + length_count[i - 1];
    }

    let mut copy_pos = dec.decode_pos;
    for (i, &len) in length_table[..size].iter().enumerate() {
        let cur = (len & 0xF) as usize;
        if cur != 0 {
            let p = copy_pos[cur] as usize;
            if p < LARGEST_TABLE_SIZE {
                dec.decode_num[p] = i as u16;
            }
            copy_pos[cur] += 1;
        }
    }

    dec.quick_bits = if size == NC || size == 299 || size == 298 {
        MAX_QUICK_DECODE_BITS
    } else {
        MAX_QUICK_DECODE_BITS.saturating_sub(3)
    };
    let quick_data_size = 1usize << dec.quick_bits;
    let mut cur_bit_length = 1usize;

    for code in 0..quick_data_size {
        let bit_field = (code as u32) << (16 - dec.quick_bits);
        while cur_bit_length < 16 && bit_field >= dec.decode_len[cur_bit_length] {
            cur_bit_length += 1;
        }
        dec.quick[code] = if cur_bit_length <= dec.quick_bits {
            let dist = bit_field.wrapping_sub(dec.decode_len[cur_bit_length - 1]);
            let pos = (dec.decode_pos[cur_bit_length] + (dist >> (16 - cur_bit_length))) as usize;
            let symbol = if pos < size { dec.decode_num[pos] } else { 0 };
            symbol << 4 | cur_bit_length as u16
        } else {
            u16::MAX
        };
    }
}

#[inline(always)]
fn prefix(bit_field: u32, dec: &DecodeTable) -> (usize, usize) {
    let code = (bit_field >> (16 - dec.quick_bits)) as usize;
    let entry = dec.quick[code];
    if entry != u16::MAX {
        return ((entry >> 4) as usize, (entry & 15) as usize);
    }
    let mut bits = 15usize;
    for i in (dec.quick_bits + 1)..15 {
        if bit_field < dec.decode_len[i] {
            bits = i;
            break;
        }
    }
    let dist = (bit_field.wrapping_sub(dec.decode_len[bits - 1])) >> (16 - bits);
    let mut pos = (dec.decode_pos[bits] + dist) as usize;
    if pos >= dec.max_num {
        pos = 0;
    }
    (dec.decode_num[pos] as usize, bits)
}

#[inline(always)]
pub(crate) fn decode_number(inp: &mut BitInput<'_>, dec: &DecodeTable) -> usize {
    let (num, len) = prefix(inp.getbits() & 0xfffe, dec);
    inp.addbits(len);
    num
}

// Una lectura cubre el símbolo principal (15 bits), la longitud (9)
// y el código de distancia (15). Solo las distancias largas pueden
// necesitar una segunda lectura antes de consumir los bits bajos.
struct Codes {
    bits: u64,
    used: usize,
}

impl Codes {
    #[inline(always)]
    fn advance(&mut self, n: usize) {
        self.bits <<= n;
        self.used += n;
    }

    #[inline(always)]
    fn number(&mut self, table: &DecodeTable) -> usize {
        let (num, len) = prefix((self.bits >> 48) as u32 & 0xfffe, table);
        self.advance(len);
        num
    }

    #[inline(always)]
    fn take(&mut self, n: usize) -> u64 {
        let result = self.bits >> (64 - n);
        self.advance(n);
        result
    }

    #[inline(always)]
    fn length(&mut self, slot: usize) -> usize {
        if slot < 8 {
            return 2 + slot;
        }
        let n = slot / 4 - 1;
        2 + ((4 | (slot & 3)) << n) + self.take(n) as usize
    }

    #[inline(always)]
    fn distance(&mut self, inp: &mut BitInput<'_>, tables: &BlockTables) -> usize {
        let slot = self.number(&tables.dd);
        if slot < 4 {
            return 1 + slot;
        }
        let n = slot / 2 - 1;
        let mut distance = 1 + ((2 | (slot & 1) as u64) << n);
        if n < 4 {
            return distance as usize + self.take(n) as usize;
        }
        if self.used + (n - 4) + 15 > 57 {
            inp.addbits(self.used);
            self.bits = inp.peek57();
            self.used = 0;
        }
        if n > 4 {
            distance += self.take(n - 4) << 4;
        }
        distance += self.number(&tables.ldd) as u64;
        usize::try_from(distance).unwrap_or(usize::MAX)
    }
}

fn read_block_header(inp: &mut BitInput<'_>, header: &mut BlockHeader) -> bool {
    inp.align_to_byte();
    if inp.in_addr + 2 > inp.end() {
        return false;
    }
    let block_flags = (inp.getbits() >> 8) as u8;
    inp.addbits(8);
    let byte_count = (((block_flags >> 3) & 3) + 1) as usize;
    if byte_count == 4 || inp.in_addr + 1 + byte_count > inp.end() {
        return false;
    }
    header.block_bit_size = ((block_flags & 7) + 1) as usize;
    let saved_checksum = (inp.getbits() >> 8) as u8;
    inp.addbits(8);

    let mut block_size = 0i64;
    for i in 0..byte_count {
        block_size += ((inp.getbits() >> 8) as i64) << (i * 8);
        inp.addbits(8);
    }
    header.block_size = block_size;
    let bs = block_size as u32;
    let checksum = (0x5Au8) ^ block_flags ^ (bs as u8) ^ ((bs >> 8) as u8) ^ ((bs >> 16) as u8);
    if checksum != saved_checksum {
        return false;
    }
    header.block_start = inp.in_addr;
    header.last_block_in_file = (block_flags & 0x40) != 0;
    header.table_present = (block_flags & 0x80) != 0;
    true
}

fn read_tables(
    inp: &mut BitInput<'_>,
    header: &BlockHeader,
    tables: &mut BlockTables,
    extra_dist: bool,
    tables_read: &mut bool,
) -> bool {
    if !header.table_present {
        return true;
    }
    let mut bit_length = [0u8; BC];
    let mut i = 0usize;
    while i < BC {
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
                while zero_count > 0 && i < BC {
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

    make_decode_tables(&bit_length, &mut tables.bd, BC);

    let table_size = if extra_dist {
        HUFF_TABLE_SIZEX
    } else {
        HUFF_TABLE_SIZEB
    };
    let mut table = [0u8; HUFF_TABLE_SIZEX];
    let mut i = 0usize;
    while i < table_size {
        if inp.in_addr > inp.end() {
            return false;
        }
        let number = decode_number(inp, &tables.bd);
        if number < 16 {
            table[i] = number as u8;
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
                return false;
            }
            while n > 0 && i < table_size {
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
            while n > 0 && i < table_size {
                table[i] = 0;
                i += 1;
                n -= 1;
            }
        }
    }
    *tables_read = true;
    let dcodes = if extra_dist { DCX } else { DCB };
    make_decode_tables(&table[..NC], &mut tables.ld, NC);
    make_decode_tables(&table[NC..NC + dcodes], &mut tables.dd, dcodes);
    make_decode_tables(&table[NC + dcodes..NC + dcodes + LDC], &mut tables.ldd, LDC);
    make_decode_tables(
        &table[NC + dcodes + LDC..NC + dcodes + LDC + RC],
        &mut tables.rd,
        RC,
    );
    true
}

fn read_filter_data(inp: &mut BitInput<'_>) -> usize {
    let byte_count = ((inp.getbits() >> 14) + 1) as usize;
    inp.addbits(2);
    let mut data = 0usize;
    for i in 0..byte_count {
        data += ((inp.getbits() >> 8) as usize) << (i * 8);
        inp.addbits(8);
    }
    data
}

fn read_filter(inp: &mut BitInput<'_>) -> UnpackFilter {
    let block_start = read_filter_data(inp);
    let mut block_length = read_filter_data(inp);
    if block_length > MAX_FILTER_BLOCK_SIZE {
        block_length = 0;
    }
    let filter_type = (inp.getbits() >> 13) as u8;
    inp.addbits(3);
    let channels = if filter_type == FILTER_DELTA {
        let ch = ((inp.getbits() >> 11) + 1) as usize;
        inp.addbits(5);
        ch
    } else {
        0
    };
    UnpackFilter {
        filter_type,
        channels,
        next_window: false,
        block_start,
        block_length,
    }
}

fn apply_filter(
    src: &mut [u8],
    dst: &mut Vec<u8>,
    flt: &UnpackFilter,
    written_file_size: u64,
) -> Option<bool> {
    let data_size = src.len();
    match flt.filter_type {
        FILTER_E8 | FILTER_E8E9 => {
            let file_offset = written_file_size as u32;
            const FILE_SIZE: u32 = 0x100_0000;
            let cmp2 = if flt.filter_type == FILTER_E8E9 {
                0xE9
            } else {
                0xE8
            };
            let mut cur_pos = 0usize;
            while cur_pos + 4 < data_size {
                let b = src[cur_pos];
                cur_pos += 1;
                if b == 0xE8 || b == cmp2 {
                    let offset = (cur_pos as u32).wrapping_add(file_offset) % FILE_SIZE;
                    let addr = u32::from_le_bytes([
                        src[cur_pos],
                        src[cur_pos + 1],
                        src[cur_pos + 2],
                        src[cur_pos + 3],
                    ]);
                    if (addr & 0x8000_0000) != 0 {
                        if (addr.wrapping_add(offset) & 0x8000_0000) == 0 {
                            src[cur_pos..cur_pos + 4]
                                .copy_from_slice(&addr.wrapping_add(FILE_SIZE).to_le_bytes());
                        }
                    } else if (addr.wrapping_sub(FILE_SIZE) & 0x8000_0000) != 0 {
                        src[cur_pos..cur_pos + 4]
                            .copy_from_slice(&addr.wrapping_sub(offset).to_le_bytes());
                    }
                    cur_pos += 4;
                }
            }
            Some(false) // salida en src
        }
        FILTER_ARM => {
            let file_offset = written_file_size as u32;
            let mut cur_pos = 0usize;
            while cur_pos + 3 < data_size {
                if src[cur_pos + 3] == 0xEB {
                    let mut offset = (src[cur_pos] as u32)
                        + ((src[cur_pos + 1] as u32) << 8)
                        + ((src[cur_pos + 2] as u32) << 16);
                    offset = offset.wrapping_sub(file_offset.wrapping_add(cur_pos as u32) / 4);
                    src[cur_pos] = offset as u8;
                    src[cur_pos + 1] = (offset >> 8) as u8;
                    src[cur_pos + 2] = (offset >> 16) as u8;
                }
                cur_pos += 4;
            }
            Some(false)
        }
        FILTER_DELTA => {
            let channels = flt.channels.max(1);
            dst.clear();
            dst.resize(data_size, 0);
            let mut src_pos = 0usize;
            for ch in 0..channels {
                let mut prev = 0u8;
                let mut dest_pos = ch;
                while dest_pos < data_size {
                    prev = prev.wrapping_sub(src[src_pos]);
                    src_pos += 1;
                    dst[dest_pos] = prev;
                    dest_pos += channels;
                }
            }
            Some(true) // salida en dst
        }
        _ => None,
    }
}

#[inline(always)]
fn copy_fixed<const N: usize>(window: &mut [u8], src: usize, dst: usize) {
    let chunk: [u8; N] = window[src..src + N].try_into().unwrap();
    window[dst..dst + N].copy_from_slice(&chunk);
}

// Cuando una coincidencia cruza el borde, copiar hasta el final de
// cualquiera de los dos tramos. Nunca leer datos que aún no se generaron.
pub(crate) fn copy_wrapped(
    window: &mut [u8],
    mut dst: usize,
    mut src: usize,
    distance: usize,
    mut remaining: usize,
) -> usize {
    let mask = window.len() - 1;
    while remaining != 0 {
        let n = remaining.min(window.len() - dst).min(window.len() - src);
        if distance == 1 {
            let value = window[src];
            window[dst..dst + n].fill(value);
        } else if distance >= n {
            window.copy_within(src..src + n, dst);
        } else if distance > 0 {
            window.copy_within(src..src + distance, dst);
            let mut done = distance;
            while done < n {
                let count = done.min(n - done);
                window.copy_within(dst..dst + count, dst + done);
                done += count;
            }
        }
        remaining -= n;
        src = (src + n) & mask;
        dst = (dst + n) & mask;
    }
    dst
}

/// Descompresor RAR 5.0/7.0 reutilizable (permite archivos sólidos).
pub struct Unpacker50 {
    window: Vec<u8>,
    win_mask: usize,
    pub(crate) win_size: usize,
    unp_ptr: usize,
    wr_ptr: usize,
    prev_ptr: usize,
    write_border: usize,
    first_win_done: bool,
    old_dist: [usize; 4],
    last_length: usize,
    tables: BlockTables,
    tables_read: bool,
    filters: Vec<UnpackFilter>,
    filter_src: Vec<u8>,
    filter_dst: Vec<u8>,
    written_file_size: u64,
    dest_unp_size: u64,
}

impl Unpacker50 {
    #[cfg(test)]
    fn new(dict_size: usize) -> Self {
        Self::try_new(dict_size).unwrap()
    }

    pub fn try_new(dict_size: usize) -> Result<Self, std::collections::TryReserveError> {
        let win_size = dict_size.next_power_of_two().max(0x20000);
        let mut window = Vec::new();
        window.try_reserve_exact(win_size)?;
        window.resize(win_size, 0);
        Ok(Self {
            window,
            win_mask: win_size - 1,
            win_size,
            unp_ptr: 0,
            wr_ptr: 0,
            prev_ptr: 0,
            write_border: win_size.min(UNPACK_MAX_WRITE),
            first_win_done: false,
            old_dist: [usize::MAX; 4],
            last_length: 0,
            tables: BlockTables::default(),
            tables_read: false,
            filters: Vec::new(),
            filter_src: Vec::new(),
            filter_dst: Vec::new(),
            written_file_size: 0,
            dest_unp_size: 0,
        })
    }

    #[inline]
    fn wrap_up(&self, ptr: usize) -> usize {
        ptr & self.win_mask
    }

    #[inline]
    fn wrap_down(&self, diff: isize) -> usize {
        (diff as usize) & self.win_mask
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
                    self.unp_ptr = self.wrap_up(self.unp_ptr + 1);
                    length -= 1;
                }
                return;
            }
        }
        if src_ptr.max(self.unp_ptr) <= self.win_size - length {
            let dst = self.unp_ptr;
            if distance >= 8 && length <= 64 && (src_ptr < dst || src_ptr - dst >= length) {
                // Coincidencias cortas (lo habitual en texto): bloques fijos
                // en línea, sin memmove y sin escribir más allá de `length`.
                // El último bloque se solapa con el anterior.
                let w = &mut self.window;
                if length >= 8 {
                    let mut done = 0;
                    while done + 8 < length {
                        copy_fixed::<8>(w, src_ptr + done, dst + done);
                        done += 8;
                    }
                    copy_fixed::<8>(w, src_ptr + length - 8, dst + length - 8);
                } else if length >= 4 {
                    copy_fixed::<4>(w, src_ptr, dst);
                    copy_fixed::<4>(w, src_ptr + length - 4, dst + length - 4);
                } else {
                    for i in 0..length {
                        w[dst + i] = w[src_ptr + i];
                    }
                }
                self.unp_ptr += length;
            } else if distance == 1 {
                let value = self.window[src_ptr];
                self.window[self.unp_ptr..self.unp_ptr + length].fill(value);
                self.unp_ptr += length;
            } else if distance >= length {
                self.window
                    .copy_within(src_ptr..src_ptr + length, self.unp_ptr);
                self.unp_ptr += length;
            } else if length >= 32 && distance != 0 {
                let start = self.unp_ptr;
                self.window.copy_within(src_ptr..src_ptr + distance, start);
                let mut done = distance;
                while done < length {
                    let n = done.min(length - done);
                    self.window.copy_within(start..start + n, start + done);
                    done += n;
                }
                self.unp_ptr += length;
            } else {
                let mut dst = self.unp_ptr;
                self.unp_ptr += length;
                while length > 0 {
                    self.window[dst] = self.window[src_ptr];
                    dst += 1;
                    src_ptr += 1;
                    length -= 1;
                }
            }
        } else {
            self.unp_ptr = copy_wrapped(&mut self.window, self.unp_ptr, src_ptr, distance, length);
        }
    }

    fn write_area(&mut self, start_ptr: usize, end_ptr: usize, out: &mut impl FnMut(&[u8])) {
        if end_ptr < start_ptr {
            self.write_area(start_ptr, self.win_size, out);
            self.write_area(0, end_ptr, out);
        } else if end_ptr > start_ptr {
            if self.written_file_size >= self.dest_unp_size {
                return;
            }
            let left =
                usize::try_from(self.dest_unp_size - self.written_file_size).unwrap_or(usize::MAX);
            let len = end_ptr - start_ptr;
            let to_write = len.min(left);
            out(&self.window[start_ptr..start_ptr + to_write]);
            self.written_file_size += len as u64;
        }
    }

    fn flush_buf(&mut self, out: &mut impl FnMut(&[u8])) {
        let mut written_border = self.wr_ptr;
        let full_write_size = self.wrap_down(self.unp_ptr as isize - written_border as isize);
        let mut write_size_left = full_write_size;
        let mut not_all_processed = false;

        let flt_count = self.filters.len();
        for i in 0..flt_count {
            if self.filters[i].filter_type == FILTER_NONE {
                continue;
            }
            if self.filters[i].next_window {
                let start = self.filters[i].block_start;
                if self.wrap_down(start as isize - self.wr_ptr as isize) <= full_write_size {
                    self.filters[i].next_window = false;
                }
                continue;
            }
            let block_start = self.filters[i].block_start;
            let block_length = self.filters[i].block_length;
            if self.wrap_down(block_start as isize - written_border as isize) < write_size_left {
                if written_border != block_start {
                    self.write_area(written_border, block_start, out);
                    written_border = block_start;
                    write_size_left =
                        self.wrap_down(self.unp_ptr as isize - written_border as isize);
                }
                if block_length <= write_size_left {
                    if block_length > 0 {
                        let block_end = self.wrap_up(block_start + block_length);
                        self.filter_src.clear();
                        self.filter_src.resize(block_length, 0);
                        if block_start < block_end || block_end == 0 {
                            self.filter_src.copy_from_slice(
                                &self.window[block_start..block_start + block_length],
                            );
                        } else {
                            let first = self.win_size - block_start;
                            self.filter_src[..first]
                                .copy_from_slice(&self.window[block_start..self.win_size]);
                            self.filter_src[first..].copy_from_slice(&self.window[..block_end]);
                        }
                        let flt = self.filters[i].clone();
                        let written = self.written_file_size;
                        let used_dst =
                            apply_filter(&mut self.filter_src, &mut self.filter_dst, &flt, written);
                        self.filters[i].filter_type = FILTER_NONE;
                        if let Some(is_dst) = used_dst {
                            let left = usize::try_from(
                                self.dest_unp_size.saturating_sub(self.written_file_size),
                            )
                            .unwrap_or(usize::MAX);
                            let slice = if is_dst {
                                &self.filter_dst[..block_length]
                            } else {
                                &self.filter_src[..block_length]
                            };
                            let to_write = slice.len().min(left);
                            out(&slice[..to_write]);
                        }
                        self.written_file_size += block_length as u64;
                        written_border = block_end;
                        write_size_left =
                            self.wrap_down(self.unp_ptr as isize - written_border as isize);
                    }
                } else {
                    self.wr_ptr = written_border;
                    for flt in &mut self.filters[i..] {
                        if flt.filter_type != FILTER_NONE {
                            flt.next_window = false;
                        }
                    }
                    not_all_processed = true;
                    break;
                }
            }
        }

        self.filters.retain(|f| f.filter_type != FILTER_NONE);
        if !not_all_processed {
            self.write_area(written_border, self.unp_ptr, out);
            self.wr_ptr = self.unp_ptr;
        }
        self.write_border = self.wrap_up(self.unp_ptr + self.win_size.min(UNPACK_MAX_WRITE));
        if self.write_border == self.unp_ptr
            || (self.wr_ptr != self.unp_ptr
                && self.wrap_down(self.wr_ptr as isize - self.unp_ptr as isize)
                    < self.wrap_down(self.write_border as isize - self.unp_ptr as isize))
        {
            self.write_border = self.wr_ptr;
        }
    }

    // Los códigos de longitud y distancia no dependen de los bytes copiados.
    // Para entradas independientes muy comprimidas podemos recorrerlos sin
    // construir la salida. Si hay filtros se conserva el diccionario original.
    pub fn measure_window(
        input: &mut BitInput<'_>,
        size: u64,
        extra: bool,
    ) -> Result<usize, &'static str> {
        let mut probe =
            Self::try_new(0x20000).map_err(|_| "Sin memoria para medir el diccionario")?;
        let mut farthest = 0;
        probe.decode::<true>(input, size, false, extra, &mut farthest, |_| {})?;
        Ok(farthest.max(0x20000))
    }

    pub fn unpack_entry(
        &mut self,
        inp: &mut BitInput<'_>,
        size: u64,
        solid: bool,
        extra: bool,
        out: impl FnMut(&[u8]),
    ) -> Result<(), &'static str> {
        self.decode::<false>(inp, size, solid, extra, &mut 0, out)
    }

    fn decode<const PROBE: bool>(
        &mut self,
        mut inp: &mut BitInput<'_>,
        unpacked_size: u64,
        solid: bool,
        extra_dist: bool,
        farthest: &mut usize,
        mut out: impl FnMut(&[u8]),
    ) -> Result<(), &'static str> {
        if !solid {
            self.old_dist = [usize::MAX; 4];
            self.last_length = 0;
            self.tables = BlockTables::default();
            self.tables_read = false;
            self.unp_ptr = 0;
            self.wr_ptr = 0;
            self.prev_ptr = 0;
            self.first_win_done = false;
            self.write_border = self.win_size.min(UNPACK_MAX_WRITE);
        }
        self.filters.clear();
        self.written_file_size = 0;
        self.dest_unp_size = unpacked_size;

        if unpacked_size == 0 {
            return Ok(());
        }

        let mut header = BlockHeader {
            block_size: -1,
            ..Default::default()
        };
        if !read_block_header(&mut inp, &mut header)
            || !read_tables(
                &mut inp,
                &header,
                &mut self.tables,
                extra_dist,
                &mut self.tables_read,
            )
            || !self.tables_read
        {
            return Err("Cabecera o tablas Huffman RAR5 inválidas");
        }

        loop {
            if inp.in_addr > inp.end() || (inp.in_addr == inp.end() && inp.in_bit != 0) {
                return Err("Bloque RAR5 truncado");
            }
            self.unp_ptr = self.wrap_up(self.unp_ptr);
            self.first_win_done |= self.prev_ptr > self.unp_ptr;
            self.prev_ptr = self.unp_ptr;

            let block_end = |h: &BlockHeader| h.block_start as i64 + h.block_size - 1;
            if (inp.in_addr as i64) >= block_end(&header) {
                let mut file_done = false;
                // El final se recalcula en cada vuelta: la cabecera cambia
                // al pasar al bloque siguiente.
                while (inp.in_addr as i64) > block_end(&header)
                    || ((inp.in_addr as i64) == block_end(&header)
                        && inp.in_bit >= header.block_bit_size)
                {
                    if header.last_block_in_file {
                        file_done = true;
                        break;
                    }
                    if !read_block_header(&mut inp, &mut header)
                        || !read_tables(
                            &mut inp,
                            &header,
                            &mut self.tables,
                            extra_dist,
                            &mut self.tables_read,
                        )
                    {
                        self.flush_buf(&mut out);
                        return Err("Bloque Huffman RAR5 inválido");
                    }
                }
                if file_done {
                    break;
                }
            }

            if self.wrap_down(self.write_border as isize - self.unp_ptr as isize)
                <= MAX_INC_LZ_MATCH
                && self.write_border != self.unp_ptr
            {
                crate::limits::check_time()?;
                self.flush_buf(&mut out);
                if self.written_file_size > self.dest_unp_size {
                    return Ok(());
                }
            }

            let mut codes = Codes {
                bits: inp.peek57(),
                used: 0,
            };
            let main_slot = codes.number(&self.tables.ld);
            if main_slot < 256 {
                self.window[self.unp_ptr] = main_slot as u8;
                self.unp_ptr += 1;
                // Con un primer literal de hasta 12 bits quedan al menos
                // 45 bits para otros cinco códigos de hasta nueve bits.
                if codes.used <= 12
                    && self.unp_ptr + 5 <= self.win_size
                    && inp.in_addr + 8 <= inp.end()
                    && inp.in_addr as i64 + 8 <= block_end(&header)
                {
                    for dst in &mut self.window[self.unp_ptr..self.unp_ptr + 5] {
                        let entry = self.tables.ld.quick
                            [(codes.bits >> (64 - MAX_QUICK_DECODE_BITS)) as usize];
                        if entry >= 256 << 4 {
                            break;
                        }
                        *dst = (entry >> 4) as u8;
                        self.unp_ptr += 1;
                        codes.advance((entry & 15) as usize);
                    }
                }
                inp.addbits(codes.used);
                continue;
            }
            if main_slot >= 262 {
                let mut length = codes.length(main_slot - 262);
                let distance = codes.distance(&mut inp, &self.tables);
                inp.addbits(codes.used);
                if distance > 0x100 {
                    length += 1;
                    if distance > 0x2000 {
                        length += 1;
                        if distance > 0x40000 {
                            length += 1;
                        }
                    }
                }
                if PROBE {
                    *farthest = (*farthest).max(distance);
                } else if distance > self.win_size {
                    return Err("Distancia superior al diccionario RAR5");
                }
                self.insert_old_dist(distance);
                self.last_length = length;
                if PROBE {
                    self.unp_ptr += length;
                } else {
                    self.copy_string(length, distance);
                }
                continue;
            }
            if main_slot == 256 {
                if PROBE {
                    return Err("El filtro requiere la ventana original");
                }
                inp.addbits(codes.used);
                let mut flt = read_filter(&mut inp);
                if self.filters.len() >= MAX_UNPACK_FILTERS {
                    self.flush_buf(&mut out);
                    if self.filters.len() >= MAX_UNPACK_FILTERS {
                        self.filters.clear();
                    }
                }
                flt.next_window = self.wr_ptr != self.unp_ptr
                    && self.wrap_down(self.wr_ptr as isize - self.unp_ptr as isize)
                        <= flt.block_start;
                flt.block_start = (flt.block_start + self.unp_ptr) % self.win_size;
                self.filters.push(flt);
                continue;
            }
            if main_slot == 257 {
                inp.addbits(codes.used);
                if self.last_length != 0 {
                    let dist = self.old_dist[0];
                    if PROBE {
                        self.unp_ptr += self.last_length;
                    } else {
                        self.copy_string(self.last_length, dist);
                    }
                }
                continue;
            }
            // 258..262
            let dist_num = main_slot - 258;
            let distance = self.old_dist[dist_num];
            for i in (1..=dist_num).rev() {
                self.old_dist[i] = self.old_dist[i - 1];
            }
            self.old_dist[0] = distance;
            let length_slot = codes.number(&self.tables.rd);
            let length = codes.length(length_slot);
            inp.addbits(codes.used);
            self.last_length = length;
            if PROBE {
                self.unp_ptr += length;
            } else {
                self.copy_string(length, distance);
            }
        }

        self.flush_buf(&mut out);
        Ok(())
    }
}

#[cfg(test)]
mod copy_tests {
    use super::*;

    #[test]
    fn distancias_rar7_con_y_sin_segunda_lectura() {
        // Códigos de 7 y 4 bits para probar todos los rangos de
        // distancia, incluso los que no caben en una máquina de 32 bits.
        let mut t = BlockTables::default();
        make_decode_tables(&[7; DCX], &mut t.dd, DCX);
        make_decode_tables(&[4; LDC], &mut t.ldd, LDC);
        for slot in 0..DCX {
            for start in 0..8 {
                for used in [1, 12, 24] {
                    let n = (slot / 2).saturating_sub(1);
                    let low = 0x2abcd12345u64 & ((1 << n) - 1);
                    let data = (((slot as u128) << n | low as u128)
                        << (128 - start - used - 7 - n))
                        .to_be_bytes();
                    let mut input = BitInput::new(&data);
                    input.addbits(start);
                    let mut codes = Codes {
                        bits: input.peek57(),
                        used: 0,
                    };
                    codes.advance(used);
                    let distance = codes.distance(&mut input, &t);
                    let base = if slot < 4 {
                        slot as u64
                    } else {
                        (2 | (slot as u64 & 1)) << n
                    };
                    assert_eq!(
                        distance,
                        usize::try_from(base + low + 1).unwrap_or(usize::MAX)
                    );
                    input.addbits(codes.used);
                    assert_eq!(input.in_addr * 8 + input.in_bit, start + used + 7 + n);
                }
            }
        }
    }

    #[test]
    fn copy_string_coincide_con_la_copia_byte_a_byte() {
        let mut u = Unpacker50::new(0x20000);
        let size = u.win_size;
        let base: Vec<u8> = (0..size).map(|i| (i * 31 + i / 251) as u8).collect();
        u.first_win_done = true;
        for unp in [0, 5, 100, 5000, size - MAX_INC_LZ_MATCH - 1, size - 3] {
            for distance in [
                1,
                2,
                7,
                8,
                9,
                15,
                16,
                63,
                64,
                100,
                size - 40,
                size - 9,
                size - 3,
                size,
            ] {
                for length in (2..80).chain([300, 4099]) {
                    u.window.copy_from_slice(&base);
                    u.unp_ptr = unp;
                    let mut expected = base.clone();
                    // Misma semántica que memmove cuando el origen va delante.
                    for i in 0..length {
                        let from = (unp + size - distance + i) % size;
                        expected[(unp + i) % size] = expected[from];
                    }
                    u.copy_string(length, distance);
                    assert!(
                        u.window == expected,
                        "unp={unp} dist={distance} len={length}"
                    );
                }
            }
        }
    }
}
