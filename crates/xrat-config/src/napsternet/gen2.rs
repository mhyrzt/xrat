use super::assets::gen2_tables;

const SHIFT_ORDER: [usize; 16] = [0, 5, 10, 15, 4, 9, 14, 3, 8, 13, 2, 7, 12, 1, 6, 11];

pub(crate) fn gen2_a16(salt: &[u8]) -> [u8; 16] {
    let tables = gen2_tables();
    let mut state = [0u8; 16];
    let copy_len = salt.len().min(16);
    state[..copy_len].copy_from_slice(&salt[..copy_len]);

    for block_index in 0..13usize {
        let block = &tables[block_index * 57344..(block_index + 1) * 57344];
        let mut permuted = [0u8; 16];
        for (index, slot) in permuted.iter_mut().enumerate() {
            *slot = state[SHIFT_ORDER[index]];
        }
        state = permuted;
        for group_index in 0..4usize {
            group(&mut state, block, group_index);
        }
    }

    let page = &tables[13 * 57344..];
    let mut output = [0u8; 16];
    for (index, slot) in output.iter_mut().enumerate() {
        *slot = page[0x100 * index + state[SHIFT_ORDER[index]] as usize];
    }
    output
}

fn group(state: &mut [u8; 16], block: &[u8], group_index: usize) {
    let offset = group_index * 4;
    let s = [
        state[offset],
        state[offset + 1],
        state[offset + 2],
        state[offset + 3],
    ];
    let base1 = 0x6000u32 + 0x1000 * group_index as u32;
    let args1 = [
        be32(block, (base1 + 4 * s[0] as u32) as usize),
        be32(block, (base1 + 0x400 + 4 * s[1] as u32) as usize),
        be32(block, (base1 + 0x800 + 4 * s[2] as u32) as usize),
        be32(block, (base1 + 0xC00 + 4 * s[3] as u32) as usize),
    ];
    let w1 = sub7dc0(
        block,
        group_index as u32,
        args1[0],
        args1[1],
        args1[2],
        args1[3],
    );
    state[offset..offset + 4].copy_from_slice(&w1);

    let base2 = 0xA000u32 + 0x1000 * group_index as u32;
    let args2 = [
        be32(block, (base2 + 4 * w1[0] as u32) as usize),
        be32(block, (base2 + 0x400 + 4 * w1[1] as u32) as usize),
        be32(block, (base2 + 0x800 + 4 * w1[2] as u32) as usize),
        be32(block, (base2 + 0xC00 + 4 * w1[3] as u32) as usize),
    ];
    let w2 = sub7dc0(
        block,
        group_index as u32,
        args2[0],
        args2[1],
        args2[2],
        args2[3],
    );
    state[offset..offset + 4].copy_from_slice(&w2);
}

fn be32(block: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        block[offset],
        block[offset + 1],
        block[offset + 2],
        block[offset + 3],
    ])
}

fn at(block: &[u8], address: u32) -> u32 {
    block[address as usize] as u32
}

pub(crate) fn sub7dc0(block: &[u8], i: u32, x3: u32, x4: u32, x5: u32, x6: u32) -> [u8; 4] {
    let (x3, x4, x5, x6) = (x3, x4, x5, x6);

    let mut x8 = i.wrapping_add(i.wrapping_shl(1));
    let mut x12 = x3 >> 0x14;
    let mut x11 = x3 >> 0x18;
    let mut x13 = (x4 >> 0x18) & 0xF;
    let mut x14 = x5 >> 0x18;
    let mut x10 = x6;
    let mut x9 = x8.wrapping_shl(3);
    x8 = x4;
    x12 &= 0xF0;
    x12 = x12.wrapping_add(x13);
    x13 = x5 >> 0x14;
    let mut x16 = x8 >> 0x1C;
    x11 &= 0xF0;
    x14 &= 0xF0;
    let mut x15 = (x6 >> 0x18) & 0xF;
    x13 &= 0xF0;
    let mut x17 = x3 >> 0x10;
    x9 = x9.wrapping_shl(8);
    x8 &= 0xF;
    x13 = x13.wrapping_add(x15);
    x17 &= 0xF0;
    x11 = x9.wrapping_add(x11);
    x14 = x9.wrapping_add(x14);
    x12 = x9.wrapping_add(x12);
    x16 = at(block, x11.wrapping_add(x16));
    x14 = x14.wrapping_add(x10 >> 28);
    x12 = at(block, x12.wrapping_add(0x200));
    x13 = x9.wrapping_add(x13);
    let mut x0 = (x6 >> 0x14) & 0xF;
    x14 = at(block, x14.wrapping_add(0x100));
    x15 = x9.wrapping_add(x16 << 4);
    x13 = at(block, x13.wrapping_add(0x300));
    x12 = x9.wrapping_add(x12 << 4);
    x16 = (x4 >> 0x14) & 0xF;
    x10 &= 0xF;
    x14 = x15.wrapping_add(x14);
    x15 = x5 >> 0x10;
    x12 = x12.wrapping_add(x13);
    x13 = x3 >> 0xC;
    x14 = at(block, x14.wrapping_add(0x400));
    x12 = at(block, x12.wrapping_add(0x500));
    x15 &= 0xF0;
    x16 = x17.wrapping_add(x16);
    x15 = x15.wrapping_add(x0);
    x0 = (x4 >> 0x10) & 0xF;
    x17 = x5 >> 0xC;
    x12 |= x14 << 4;
    x13 &= 0xF0;
    x14 = (x6 >> 0x10) & 0xF;
    x13 = x13.wrapping_add(x0);
    x17 &= 0xF0;
    x16 = x9.wrapping_add(x16);
    let out0 = x12 & 0xFF;
    x13 = x9.wrapping_add(x13);
    x12 = x17.wrapping_add(x14);
    x14 = at(block, x16.wrapping_add(0x600));
    x13 = at(block, x13.wrapping_add(0x800));
    x15 = x9.wrapping_add(x15);
    x12 = x9.wrapping_add(x12);
    x15 = at(block, x15.wrapping_add(0x700));
    x16 = x5 >> 8;
    x12 = at(block, x12.wrapping_add(0x900));
    x14 = x9.wrapping_add(x14 << 4);
    x13 = x9.wrapping_add(x13 << 4);
    x0 = (x6 >> 0xC) & 0xF;
    x17 = x3 >> 8;
    x14 = x14.wrapping_add(x15);
    x12 = x13.wrapping_add(x12);
    x13 = x16 & 0xF0;
    x14 = at(block, x14.wrapping_add(0xA00));
    x12 = at(block, x12.wrapping_add(0xB00));
    x15 = x3 >> 4;
    x13 = x13.wrapping_add(x0);
    x0 = (x4 >> 8) & 0xF;
    x16 = (x4 >> 0xC) & 0xF;
    x12 |= x14 << 4;
    x14 = x15 & 0xF0;
    x17 &= 0xF0;
    x14 = x14.wrapping_add(x0);
    x15 = x9.wrapping_add(0xC00);
    x0 = x5 >> 4;
    x17 = x15.wrapping_add(x17);
    let out1 = x12 & 0xFF;
    x12 = (x6 >> 8) & 0xF;
    x16 = at(block, x17.wrapping_add(x16));
    x14 = x9.wrapping_add(x14);
    x17 = x0 & 0xF0;
    x14 = at(block, x14.wrapping_add(0xE00));
    x12 = x17.wrapping_add(x12);
    x13 = x15.wrapping_add(x13);
    x12 = x9.wrapping_add(x12);
    x13 = at(block, x13.wrapping_add(0x100));
    x15 = x9.wrapping_add(x16 << 4);
    x12 = at(block, x12.wrapping_add(0xF00));
    x14 = x9.wrapping_add(x14 << 4);
    x16 = 0x1000;
    x13 = x15.wrapping_add(x13);
    x17 = (x6 >> 4) & 0xF;
    x0 = x5 & 0xF0;
    x12 = x14.wrapping_add(x12);
    x14 = 0x1100;
    x13 = at(block, x13.wrapping_add(x16));
    x12 = at(block, x12.wrapping_add(x14));
    x14 = 0x1200;
    x15 = (x4 >> 4) & 0xF;
    x16 = x3 & 0xF0;
    x17 = x0.wrapping_add(x17);
    x14 = x9.wrapping_add(x14);
    x12 |= x13 << 4;
    x13 = (x3 & 0xF) << 4;
    x16 = x14.wrapping_add(x16);
    let out2 = x12 & 0xFF;
    x8 = x13.wrapping_add(x8);
    x12 = x14.wrapping_add(x17);
    x14 = (x5 & 0xF) << 4;
    x13 = at(block, x16.wrapping_add(x15));
    x8 = x9.wrapping_add(x8);
    x15 = 0x1400;
    x12 = at(block, x12.wrapping_add(0x100));
    x8 = at(block, x8.wrapping_add(x15));
    x10 = x14.wrapping_add(x10);
    x14 = 0x1500;
    x10 = x9.wrapping_add(x10);
    x13 = x9.wrapping_add(x13 << 4);
    x10 = at(block, x10.wrapping_add(x14));
    x8 = x9.wrapping_add(x8 << 4);
    x9 = x13.wrapping_add(x12);
    x12 = 0x1600;
    x8 = x8.wrapping_add(x10);
    x10 = 0x1700;
    x9 = at(block, x9.wrapping_add(x12));
    x8 = at(block, x8.wrapping_add(x10));
    x8 |= x9 << 4;
    let out3 = x8 & 0xFF;

    [out0 as u8, out1 as u8, out2 as u8, out3 as u8]
}
