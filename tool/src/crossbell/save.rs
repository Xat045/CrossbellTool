//! Zero / Azure saves: zstd compression as the game does it and portraits from faces.bin (the fields are in ed7save.rs).
//!
//! A save is one zstd frame; at 0x8 of the data a u32 checksum: CRC32 (table 0xEDB88320) with the initial value "size of the data
//! after the field" and no final XOR, over the bytes from 0xC to the end. The game expects the zstd frame with the content size
//! in the header (FHD 0xA0) and without a zstd checksum.
//!
//! Сохранения Zero / Azure: сжатие zstd как у игры и портреты из faces.bin (разбор полей — в ed7save.rs).
//!
//! Сохранение — один кадр zstd; в данных 0x8 u32 — контрольная сумма: CRC32 (таблица 0xEDB88320) с начальным значением
//! «размер данных после поля» и без финального XOR, по байтам с 0xC до конца. Кадр zstd игра ждёт с размером содержимого
//! в заголовке (FHD 0xA0) и без контрольной суммы zstd.

#[allow(unused_imports)]
use crate::{leprintln, lformat, lprintln};
#[allow(unused_imports)]
use crate::lang::tr;
fn crc_table() -> [u32; 256] {
	let mut t = [0u32; 256];
	for i in 0..256u32 {
		let mut c = i;
		for _ in 0..8 {
			c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
		}
		t[i as usize] = c;
	}
	t
}

/// Checksum of the save (field 0x8).
///
/// Контрольная сумма сохранения (поле 0x8).
pub fn checksum(d: &[u8]) -> u32 {
	let t = crc_table();
	let mut c = (d.len() - 0xC) as u32;
	for &b in &d[0xC..] {
		c = t[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
	}
	c
}

/// zstd with a frame header like the game's: FHD 0xA0 (single segment, 4-byte content size), no zstd checksum.
///
/// zstd с заголовком кадра как у игры: FHD 0xA0 (один сегмент, размер содержимого 4 байта), без суммы zstd.
pub fn pack(d: &[u8]) -> Vec<u8> {
	let z = ruzstd::encoding::compress_to_vec(d, ruzstd::encoding::CompressionLevel::Fastest);
	let fhd = z[4];
	let single = fhd & 0x20 != 0;
	let fcs_len = match fhd >> 6 {
		0 => usize::from(single),
		1 => 2,
		2 => 4,
		_ => 8,
	};
	let did_len = [0usize, 1, 2, 4][(fhd & 3) as usize];
	let start = 5 + usize::from(!single) + did_len + fcs_len;
	let mut p = start;
	loop {
		let h = u32::from_le_bytes([z[p], z[p + 1], z[p + 2], 0]);
		let typ = (h >> 1) & 3;
		p += 3 + if typ == 1 { 1 } else { (h >> 3) as usize };
		if h & 1 != 0 {
			break;
		}
	}
	let mut out = vec![0x28, 0xB5, 0x2F, 0xFD, 0xA0];
	out.extend((d.len() as u32).to_le_bytes());
	out.extend(&z[start..p]);
	out
}

/// Portraits from faces.bin: "KFACE1\0\0", a count, then number (u32), length (u32), PNG.
///
/// Портреты из faces.bin: «KFACE1\0\0», число, затем номер (u32), длина (u32), PNG.
pub fn faces(b: &[u8]) -> std::collections::HashMap<u32, Vec<u8>> {
	let mut m = std::collections::HashMap::new();
	if b.len() < 12 || &b[..6] != b"KFACE1" {
		return m;
	}
	let u = |o: usize| b.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
	let mut o = 12;
	for _ in 0..u(8).unwrap_or(0) {
		let (Some(id), Some(len)) = (u(o), u(o + 4)) else { break };
		let Some(png) = b.get(o + 8..o + 8 + len as usize) else { break };
		m.insert(id, png.to_vec());
		o += 8 + len as usize;
	}
	m
}
