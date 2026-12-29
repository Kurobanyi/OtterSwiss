// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Intérprete de filtros históricos. Toda dirección pertenece a la RAM virtual.
use super::{read_filter_bits as bits, vm_read_data as number, BitInput};

const RAM: usize = 0x40000;
pub(super) const GLOBAL: usize = 0x3c000;
const FIXED: usize = 64;
pub(super) const MAX_DATA: usize = 0x2000 - FIXED;
const CARRY: u32 = 1;
const ZERO: u32 = 2;
const SIGN: u32 = 1 << 31;
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy)]
enum Arg {
    Reg(usize),
    Imm(u32),
    Mem(Option<usize>, u32),
}

fn argument(input: &mut BitInput<'_>, byte: bool) -> Result<Arg> {
    if bits(input, 1)? != 0 {
        return Ok(Arg::Reg(bits(input, 3)? as usize));
    }
    if bits(input, 1)? == 0 {
        return Ok(Arg::Imm(if byte {
            bits(input, 8)?
        } else {
            number(input)?
        }));
    }
    let base = bits(input, 1)? != 0;
    let reg = if base && bits(input, 1)? != 0 {
        None
    } else {
        Some(bits(input, 3)? as usize)
    };
    Ok(Arg::Mem(reg, if base { number(input)? } else { 0 }))
}

struct Instruction {
    opcode: u32,
    byte: bool,
    left: Arg,
    right: Arg,
}

pub(super) struct Program {
    code: Vec<Instruction>,
    constants: Vec<u8>,
    saved: Vec<u8>,
}

impl Program {
    pub(super) fn parse(raw: &[u8]) -> Result<Self> {
        if raw.len() < 2 || raw.iter().fold(0, |acc, b| acc ^ b) != 0 {
            return Err("Checksum RarVM incorrecto");
        }
        let mut input = BitInput::new(&raw[1..]);
        let mut constants = Vec::new();
        if bits(&mut input, 1)? != 0 {
            let size = number(&mut input)? as usize;
            if size >= MAX_DATA {
                return Err("Datos estáticos RarVM demasiado grandes");
            }
            for _ in 0..=size {
                constants.push(bits(&mut input, 8)? as u8);
            }
        }
        let mut code = Vec::new();
        while input.in_addr < input.end() {
            let remaining = (input.end() - input.in_addr) * 8 - input.in_bit;
            if remaining < 8 && input.getbits() == 0 {
                break;
            }
            let opcode = if bits(&mut input, 1)? == 0 {
                bits(&mut input, 3)?
            } else {
                8 + bits(&mut input, 5)?
            };
            let byte = matches!(opcode, 0..=3 | 6..=7 | 9..=12 | 23..=27 | 34..=38)
                && bits(&mut input, 1)? != 0;
            let arity = match opcode {
                22 | 28..=31 | 39 => 0,
                4..=8 | 13..=21 | 23 | 27 => 1,
                _ => 2,
            };
            let mut left = if arity > 0 {
                argument(&mut input, byte)?
            } else {
                Arg::Imm(0)
            };
            let right = if arity == 2 {
                argument(&mut input, byte)?
            } else {
                Arg::Imm(0)
            };
            if matches!(opcode, 4 | 5 | 8 | 13..=18 | 21) {
                if let Arg::Imm(value) = left {
                    let target = match value {
                        0..=7 => code.len() as i64 + value as i64,
                        8..=15 => code.len() as i64 + value as i64 - 16,
                        16..=135 => code.len() as i64 + value as i64 - 8,
                        136..=255 => code.len() as i64 + value as i64 - 264,
                        _ => (value - 256) as i64,
                    };
                    left = Arg::Imm(target as u32);
                }
            }
            code.push(Instruction {
                opcode,
                byte,
                left,
                right,
            });
        }
        code.push(Instruction {
            opcode: 22,
            byte: false,
            left: Arg::Imm(0),
            right: Arg::Imm(0),
        });
        Ok(Self {
            code,
            constants,
            saved: Vec::new(),
        })
    }

    pub(super) fn execute(
        &mut self,
        vm: &mut Machine,
        data: &mut Vec<u8>,
        regs: [u32; 7],
        offset: u64,
        extra: &[u8],
        budget: &mut usize,
    ) -> Result<()> {
        if vm.mem.is_empty() {
            vm.mem.resize(RAM + 3, 0);
        } else {
            vm.mem.fill(0);
        }
        vm.regs = [0; 8];
        vm.flags = 0;
        vm.mem[..data.len()].copy_from_slice(data);
        vm.regs[..7].copy_from_slice(&regs);
        vm.regs[6] = offset as u32;
        vm.regs[7] = RAM as u32;
        for (i, value) in regs.into_iter().enumerate() {
            vm.store(GLOBAL + 4 * i, value);
        }
        vm.store(GLOBAL + 0x1c, data.len() as u32);
        vm.store(GLOBAL + 0x20, 0);
        vm.store(GLOBAL + 0x24, offset as u32);
        vm.store(GLOBAL + 0x28, (offset >> 32) as u32);
        vm.store(GLOBAL + 0x2c, regs[5]);
        vm.mem[GLOBAL + 0x30..GLOBAL + FIXED].fill(0);
        let params = if self.saved.is_empty() {
            extra
        } else {
            &self.saved
        };
        let start = GLOBAL + FIXED;
        let end = start + params.len();
        vm.mem[start..end].copy_from_slice(params);
        let count = self.constants.len().min(MAX_DATA - params.len());
        vm.mem[end..end + count].copy_from_slice(&self.constants[..count]);
        vm.run(&self.code, budget)?;
        let pos = vm.load(GLOBAL + 0x20) as usize & (RAM - 1);
        let size = vm.load(GLOBAL + 0x1c) as usize & (RAM - 1);
        if pos + size > RAM {
            return Err("Salida RarVM fuera de rango");
        }
        let keep = (vm.load(GLOBAL + 0x30) as usize).min(MAX_DATA);
        self.saved.clear();
        self.saved.extend_from_slice(&vm.mem[start..start + keep]);
        data.clear();
        data.extend_from_slice(&vm.mem[pos..pos + size]);
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Machine {
    mem: Vec<u8>,
    regs: [u32; 8],
    flags: u32,
}

impl Machine {
    fn load(&self, pos: usize) -> u32 {
        u32::from_le_bytes(self.mem[pos..pos + 4].try_into().unwrap())
    }

    fn store(&mut self, pos: usize, value: u32) {
        self.mem[pos..pos + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn resolve(&self, arg: Arg) -> Arg {
        if let Arg::Mem(reg, base) = arg {
            let addr = base.wrapping_add(reg.map_or(0, |i| self.regs[i]));
            Arg::Mem(None, addr & (RAM as u32 - 1))
        } else {
            arg
        }
    }

    fn read(&self, arg: Arg) -> u32 {
        match arg {
            Arg::Reg(i) => self.regs[i],
            Arg::Imm(n) => n,
            Arg::Mem(_, pos) => self.load(pos as usize),
        }
    }

    fn write(&mut self, arg: Arg, value: u32, byte: bool) -> Result<()> {
        let value = if byte {
            (self.read(arg) & !255) | (value & 255)
        } else {
            value
        };
        match arg {
            Arg::Reg(i) => self.regs[i] = value,
            Arg::Imm(_) => return Err("Destino RarVM inválido"),
            Arg::Mem(_, pos) => self.store(pos as usize, value),
        }
        Ok(())
    }

    fn push(&mut self, value: u32) {
        self.regs[7] = self.regs[7].wrapping_sub(4);
        self.store(self.regs[7] as usize & (RAM - 1), value);
    }

    fn pop(&mut self) -> u32 {
        let value = self.load(self.regs[7] as usize & (RAM - 1));
        self.regs[7] = self.regs[7].wrapping_add(4);
        value
    }

    fn run(&mut self, code: &[Instruction], budget: &mut usize) -> Result<()> {
        let mut pc = 0usize;
        while let Some(cmd) = code.get(pc) {
            *budget = budget
                .checked_sub(1)
                .ok_or("Límite de instrucciones RarVM")?;
            pc += 1;
            let left = self.resolve(cmd.left);
            let right = self.resolve(cmd.right);
            let mask = if cmd.byte { 255 } else { u32::MAX };
            let a = self.read(left) & mask;
            let b = self.read(right) & mask;
            let op = cmd.opcode;
            let carry = self.flags & CARRY;
            let mut overflow = false;
            let value = match op {
                0 => b,
                1 | 3 | 38 => {
                    let borrow = if op == 38 { carry } else { 0 };
                    overflow = a < b || (a == b && borrow != 0);
                    a.wrapping_sub(b).wrapping_sub(borrow)
                }
                2 | 37 => {
                    let sum = a as u64 + b as u64 + if op == 37 { carry as u64 } else { 0 };
                    overflow = sum > mask as u64;
                    sum as u32
                }
                4 | 5 | 8 | 13..=18 | 21 => {
                    let take = match op {
                        4 => self.flags & ZERO != 0,
                        5 => self.flags & ZERO == 0,
                        13 => self.flags & SIGN != 0,
                        14 => self.flags & SIGN == 0,
                        15 => carry != 0,
                        16 => self.flags & (CARRY | ZERO) != 0,
                        17 => self.flags & (CARRY | ZERO) == 0,
                        18 => carry == 0,
                        _ => true,
                    };
                    if take {
                        if op == 21 {
                            self.push(pc as u32);
                        }
                        pc = a as usize;
                    }
                    continue;
                }
                6 => a.wrapping_add(1),
                7 => a.wrapping_sub(1),
                9 => a ^ b,
                10 | 12 => a & b,
                11 => a | b,
                19 => {
                    self.push(a);
                    continue;
                }
                20 => self.pop(),
                22 => {
                    if self.regs[7] >= RAM as u32 {
                        return Ok(());
                    }
                    pc = self.pop() as usize;
                    continue;
                }
                23 => !a,
                24 => {
                    overflow = b != 0 && a.wrapping_shl(b - 1) & SIGN != 0;
                    a.wrapping_shl(b)
                }
                25 | 26 => {
                    overflow = b != 0 && a.wrapping_shr(b - 1) & 1 != 0;
                    if op == 25 {
                        a.wrapping_shr(b)
                    } else {
                        (a as i32).wrapping_shr(b) as u32
                    }
                }
                27 => {
                    overflow = a != 0;
                    a.wrapping_neg()
                }
                28 => {
                    for reg in self.regs {
                        self.push(reg);
                    }
                    continue;
                }
                29 => {
                    let mut restored = [0; 8];
                    for reg in restored.iter_mut().rev() {
                        *reg = self.pop();
                    }
                    self.regs = restored;
                    continue;
                }
                30 => {
                    self.push(self.flags);
                    continue;
                }
                31 => {
                    self.flags = self.pop();
                    continue;
                }
                32 => b & 255,
                33 => b as i8 as u32,
                34 => {
                    self.write(right, a, cmd.byte)?;
                    b
                }
                35 => a.wrapping_mul(b),
                36 => a.checked_div(b).unwrap_or(a),
                39 => continue,
                _ => return Err("Instrucción RarVM inválida"),
            };
            if matches!(op, 1..=3 | 6..=7 | 9..=12 | 24..=27 | 37..=38) {
                self.flags = if value & mask == 0 {
                    ZERO
                } else {
                    value & SIGN
                };
                self.flags |= u32::from(overflow);
            }
            if !matches!(op, 1 | 12) {
                self.write(left, value, cmd.byte)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(bits: &str) -> Program {
        let mut bits = bits.replace(' ', "");
        while bits.len() % 8 != 0 {
            bits.push('0');
        }
        let mut raw = vec![0];
        for byte in bits.as_bytes().chunks_exact(8) {
            let value = u8::from_str_radix(std::str::from_utf8(byte).unwrap(), 2).unwrap();
            raw[0] ^= value;
            raw.push(value);
        }
        Program::parse(&raw).unwrap()
    }

    #[test]
    fn byte_xor_and_return() {
        // XOR.B [R0], 0xff; RET
        let mut filter = program("0 100001 1 010000 00 11111111 101110");
        let mut data = vec![0x12, 0x34];
        let mut budget = 2;
        filter
            .execute(
                &mut Machine::default(),
                &mut data,
                [0; 7],
                0,
                &[],
                &mut budget,
            )
            .unwrap();
        assert_eq!(data, [0xed, 0x34]);
        assert_eq!(budget, 0);
    }

    #[test]
    fn byte_filter_preserves_adjacent_bytes_on_reuse() {
        // MOV.B [R0], 0x42 seguido de RET.
        let mut filter = program("0 0000 1 010000 00 01000010 101110");
        let mut vm = Machine::default();
        for offset in [0, 1, 2] {
            let mut data = vec![0x77; 3];
            let mut regs = [0; 7];
            regs[0] = offset;
            let mut budget = 2;
            filter
                .execute(&mut vm, &mut data, regs, 0, &[], &mut budget)
                .unwrap();
            let mut expected = vec![0x77; 3];
            expected[offset as usize] = 0x42;
            assert_eq!(data, expected);
        }
    }

    #[test]
    fn looping_filter_exhausts_budget() {
        let mut filter = program("0 100000 00 000000");
        let mut budget = 8;
        let mut data = vec![7];
        assert!(filter
            .execute(
                &mut Machine::default(),
                &mut data,
                [0; 7],
                0,
                &[],
                &mut budget
            )
            .is_err());
        assert_eq!(budget, 0);
        assert_eq!(data, [7]);
    }
}
