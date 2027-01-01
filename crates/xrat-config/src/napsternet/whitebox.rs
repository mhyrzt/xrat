use sha2::{Digest, Sha256};

use super::assets::tables;
use super::util::b64_decode_any;

const SHIFT_ORDER: [usize; 16] = [0, 5, 10, 15, 4, 9, 14, 3, 8, 13, 2, 7, 12, 1, 6, 11];

pub struct NpvtDecrypter {
    ty: &'static [u32],
    mbl: &'static [u32],
    xt: &'static [u8],
    tlast: &'static [u8],
}

impl Default for NpvtDecrypter {
    fn default() -> Self {
        Self::new()
    }
}

impl NpvtDecrypter {
    pub fn new() -> Self {
        let tables = tables();
        Self {
            ty: &tables.ty,
            mbl: &tables.mbl,
            xt: &tables.xt,
            tlast: &tables.tlast,
        }
    }

    pub fn decrypt_text(&self, raw_text: &str) -> Vec<Vec<u8>> {
        let normalized = raw_text.replace("NPVTSUB1", ",").replace("NPVT1", ",");
        let mut output = Vec::new();
        for token in normalized.split(',') {
            let token = token.trim();
            if token.is_empty() {
                continue;
            }
            let compact: String = token.chars().filter(|c| !c.is_whitespace()).collect();
            let Some(blob) = b64_decode_any(&compact) else {
                continue;
            };
            if blob.len() < 32 {
                continue;
            }
            let mut nonce = [0u8; 16];
            nonce.copy_from_slice(&blob[..16]);
            output.push(self.counter_crypt(&nonce, &blob[16..], self.tlast));
        }
        output
    }

    pub(crate) fn custodian_kdks(&self, salt: &[u8]) -> Vec<[u8; 32]> {
        let tables = tables();
        let mut material = [0u8; 32];
        let copy_len = salt.len().min(16);
        material[..copy_len].copy_from_slice(&salt[..copy_len]);
        let mut nonce = [0u8; 16];
        nonce.copy_from_slice(&material[..16]);
        let data = material[16..].to_vec();
        let prefix = b"npvtunnel/appkey/v1 ";
        tables
            .tlast_variants
            .iter()
            .map(|variant| {
                let stream = self.counter_crypt(&nonce, &data, variant);
                let mut hasher = Sha256::new();
                hasher.update(prefix);
                hasher.update(stream);
                hasher.finalize().into()
            })
            .collect()
    }

    pub(crate) fn counter_crypt(&self, nonce: &[u8; 16], data: &[u8], tlast: &[u8]) -> Vec<u8> {
        let mut counter = *nonce;
        let mut output = vec![0u8; data.len()];
        for (chunk_index, chunk) in data.chunks(16).enumerate() {
            let keystream = self.core(counter, tlast);
            for index in (0..16).rev() {
                counter[index] = counter[index].wrapping_add(1);
                if counter[index] != 0 {
                    break;
                }
            }
            let offset = chunk_index * 16;
            for (index, byte) in chunk.iter().enumerate() {
                output[offset + index] = byte ^ keystream[index];
            }
        }
        output
    }

    pub(crate) fn core(&self, block: [u8; 16], tlast: &[u8]) -> [u8; 16] {
        let mut buffer = [0u8; 16];
        for (index, slot) in buffer.iter_mut().enumerate() {
            *slot = block[SHIFT_ORDER[index]];
        }

        for i11 in 0..4usize {
            let i13 = i11 * 4;
            let i14 = i13 + 1;
            let i15 = i13 + 2;
            let i16 = i13 + 3;

            let ic = self.ty[i13 * 256 + buffer[i13] as usize];
            let ic2 = self.ty[i14 * 256 + buffer[i14] as usize];
            let ic3 = self.ty[i15 * 256 + buffer[i15] as usize];
            let ic4 = self.ty[i16 * 256 + buffer[i16] as usize];

            for i17 in 0..4usize {
                let i18 = i11 * 24 + i17 * 6;
                let i19 = i17 * 8;
                let i20 = 28 - i19;
                let i22 = 24 - i19;

                let n1 = ((ic >> i20) & 15) as usize;
                let n2 = ((ic2 >> i20) & 15) as usize;
                let n3 = ((ic3 >> i20) & 15) as usize;
                let n4 = ((ic4 >> i20) & 15) as usize;
                let b10 = self.xt[(i18 * 16 + n1) * 16 + n2] as usize;
                let b11 = self.xt[(i18 * 16 + n3) * 16 + n4] as usize;

                let m1 = ((ic >> i22) & 15) as usize;
                let m2 = ((ic2 >> i22) & 15) as usize;
                let m3 = ((ic3 >> i22) & 15) as usize;
                let m4 = ((ic4 >> i22) & 15) as usize;
                let lo_index = self.xt[(i18 + 2) * 256 + m1 * 16 + m2] as usize * 16
                    + self.xt[(i18 + 3) * 256 + m3 * 16 + m4] as usize;
                let lo = self.xt[(i18 + 5) * 256 + lo_index] as u32;
                let hi = self.xt[(i18 + 4) * 256 + b10 * 16 + b11] as u32;
                buffer[i13 + i17] = (lo | (hi << 4)) as u8;
            }

            let ic5 = self.mbl[i13 * 256 + buffer[i13] as usize];
            let ic6 = self.mbl[i14 * 256 + buffer[i14] as usize];
            let ic7 = self.mbl[i15 * 256 + buffer[i15] as usize];
            let ic8 = self.mbl[i16 * 256 + buffer[i16] as usize];

            for i27 in 0..4usize {
                let i28 = i11 * 24 + i27 * 6;
                let i29 = i27 * 8;
                let i30 = 28 - i29;
                let i31 = 24 - i29;

                let n1 = ((ic5 >> i30) & 15) as usize;
                let n2 = ((ic6 >> i30) & 15) as usize;
                let n3 = ((ic7 >> i30) & 15) as usize;
                let n4 = ((ic8 >> i30) & 15) as usize;
                let a1 = self.xt[(i28 * 16 + n1) * 16 + n2] as usize;
                let a2 = self.xt[(i28 * 16 + n3) * 16 + n4] as usize;
                let hi = self.xt[(i28 + 4) * 256 + a1 * 16 + a2] as u32;

                let m1 = ((ic5 >> i31) & 15) as usize;
                let m2 = ((ic6 >> i31) & 15) as usize;
                let m3 = ((ic7 >> i31) & 15) as usize;
                let m4 = ((ic8 >> i31) & 15) as usize;
                let b1 = self.xt[(i28 + 2) * 256 + m1 * 16 + m2] as usize;
                let b2 = self.xt[(i28 + 3) * 256 + m3 * 16 + m4] as usize;
                let lo = self.xt[(i28 + 5) * 256 + b1 * 16 + b2] as u32;

                buffer[i13 + i27] = ((hi << 4) | lo) as u8;
            }
        }

        let mut permuted = [0u8; 16];
        for (index, slot) in permuted.iter_mut().enumerate() {
            *slot = buffer[SHIFT_ORDER[index]];
        }

        let mut output = [0u8; 16];
        for (index, slot) in output.iter_mut().enumerate() {
            *slot = tlast[index * 256 + permuted[index] as usize];
        }
        output
    }
}
