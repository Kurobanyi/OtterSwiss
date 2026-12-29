// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Port de `getbits.hpp` (UnRAR 7.2.4): lector de bits MSB-first.

use std::borrow::Cow;
use std::io::Read;

pub struct BitInput<'a> {
    buf: Cow<'a, [u8]>,
    base: usize,
    reader: Option<&'a mut dyn Read>,
    refill_at: usize,
    error: Option<std::io::Error>,
    pub in_addr: usize,
    pub in_bit: usize,
}

impl<'a> BitInput<'a> {
    pub const fn new(buf: &'a [u8]) -> Self {
        Self {
            buf: Cow::Borrowed(buf),
            base: 0,
            reader: None,
            refill_at: usize::MAX,
            error: None,
            in_addr: 0,
            in_bit: 0,
        }
    }

    // Las entradas pequeñas caben en el búfer del trabajador. No hace
    // falta reservar ni inicializar 256 KiB para cada una.
    pub fn packed(reader: &'a mut dyn Read, size: u64, buf: &'a mut [u8]) -> Result<Self, String> {
        if size > buf.len() as u64 {
            return Ok(Self::stream(reader));
        }
        let bytes = &mut buf[..size as usize];
        reader.read_exact(bytes).map_err(|err| err.to_string())?;
        Ok(Self::new(bytes))
    }

    fn stream(reader: &'a mut dyn Read) -> Self {
        let mut input = Self::new(&[]);
        input.buf = Cow::Owned(Vec::with_capacity(256 * 1024 + 16));
        input.reader = Some(reader);
        input.refill();
        input
    }

    pub fn end(&self) -> usize {
        self.base + self.buf.len()
    }

    // Las posiciones de bloque son absolutas. Se conservan los bytes de
    // anticipación y el bit actual al desplazar la ventana de entrada.
    #[cold]
    fn refill(&mut self) {
        let Some(reader) = self.reader.as_mut() else {
            return;
        };
        let buf = self.buf.to_mut();
        let consumed = (self.in_addr - self.base).min(buf.len());
        let keep = buf.len() - consumed;
        buf.copy_within(consumed.., 0);
        self.base += consumed;
        buf.resize(keep + 256 * 1024, 0);
        let mut n = keep;
        while n < buf.len() {
            match reader.read(&mut buf[n..]) {
                Ok(0) => {
                    self.reader = None;
                    break;
                }
                Ok(count) => n += count,
                Err(err) => {
                    self.error = Some(err);
                    self.reader = None;
                    break;
                }
            }
        }
        buf.truncate(n);
        // Solo el recorrido lento de lectura actualiza este umbral.
        self.refill_at = if self.reader.is_some() {
            (self.base + n).saturating_sub(16)
        } else {
            usize::MAX
        };
    }

    pub fn finish(&mut self) -> Result<(), String> {
        if let Some(err) = self.error.take() {
            return Err(err.to_string());
        }
        // El último símbolo puede preceder al relleno o al final físico.
        if let Some(reader) = self.reader.take() {
            let buf = self.buf.to_mut();
            while reader
                .read(&mut buf[..256 * 1024])
                .map_err(|e| e.to_string())?
                != 0
            {}
        }
        Ok(())
    }

    #[inline]
    pub fn byte_at(&self, idx: usize) -> u8 {
        self.buf.get(idx - self.base).copied().unwrap_or(0)
    }

    #[inline(always)]
    pub fn addbits(&mut self, bits: usize) {
        let total = bits + self.in_bit;
        self.in_addr += total >> 3;
        self.in_bit = total & 7;
        if self.in_addr >= self.refill_at {
            self.refill();
        }
    }

    /// Devuelve 16 bits alineados a la izquierda desde `(in_addr, in_bit)`.
    #[inline(always)]
    pub fn getbits(&self) -> u32 {
        let a = self.in_addr - self.base;
        let bit_field = if a + 4 <= self.buf.len() {
            let v = u32::from_be_bytes([
                self.buf[a],
                self.buf[a + 1],
                self.buf[a + 2],
                self.buf[a + 3],
            ]);
            v >> (16 - self.in_bit)
        } else {
            let mut v = (self.byte_at(self.in_addr) as u32) << 16;
            v |= (self.byte_at(self.in_addr + 1) as u32) << 8;
            v |= self.byte_at(self.in_addr + 2) as u32;
            v >> (8 - self.in_bit)
        };
        bit_field & 0xFFFF
    }

    /// Los 57 bits altos siempre son válidos, aun con siete bits de
    /// desplazamiento. Como getbits, rellena con ceros al final del flujo.
    #[inline(always)]
    pub fn peek57(&self) -> u64 {
        let a = self.in_addr - self.base;
        let v = if let Some(bytes) = self.buf.get(a..a + 8) {
            u64::from_be_bytes(bytes.try_into().unwrap())
        } else {
            let mut b = [0; 8];
            for (i, slot) in b.iter_mut().enumerate() {
                *slot = self.byte_at(self.in_addr + i);
            }
            u64::from_be_bytes(b)
        };
        v << self.in_bit
    }

    #[inline]
    pub fn align_to_byte(&mut self) {
        let rem = (8 - self.in_bit) & 7;
        self.addbits(rem);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unaligned_reads_across_refills() {
        let bytes: Vec<u8> = (0..600_000usize).map(|i| (i * 73) as u8).collect();
        let mut reader = bytes.as_slice();
        let mut stream = BitInput::stream(&mut reader);
        let mut reference = BitInput::new(&bytes);
        while reference.in_addr < bytes.len() {
            assert_eq!(stream.peek57(), reference.peek57());
            assert_eq!(stream.peek57() >> 48, reference.getbits() as u64);
            assert_eq!(stream.getbits(), reference.getbits());
            stream.addbits(37);
            reference.addbits(37);
        }
        stream.finish().unwrap();
    }

    #[test]
    fn packed_uses_only_the_current_entry() {
        let mut buf = [0xff; 8];
        let data = [0x12, 0x34, 0x56];
        let mut reader = &data[..];
        let mut input = BitInput::packed(&mut reader, 3, &mut buf).unwrap();
        input.addbits(4);
        assert_eq!(input.peek57(), 0x2345600000000000);
        input.finish().unwrap();
        assert!(BitInput::packed(&mut &data[..], 4, &mut buf).is_err());
    }

    #[test]
    fn late_read_error_is_not_padding() {
        struct Failed;
        impl Read for Failed {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("datos truncados"))
            }
        }
        let mut reader = std::io::repeat(0).take(256 * 1024).chain(Failed);
        let mut input = BitInput::stream(&mut reader);
        assert_eq!(input.finish().unwrap_err(), "datos truncados");
    }
}
