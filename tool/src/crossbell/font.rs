#[allow(unused_imports)]
use crate::{leprintln, lformat, lprintln};
#[allow(unused_imports)]
use crate::lang::tr;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
use serde_json::{json, Value};

const EMPTY: u32 = 0xFFFF_FFFF;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Glyph {
	pub code: u32,
	pub w: u16,
	pub h: u16,
	pub y: i16,
	pub x: i16,
	pub adv: i16,
	pub flag: u16,
	pub pix: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
	pub cell: u16,
	pub glyphs: Vec<Glyph>,
	pub align: u32,
}

fn u16_at(d: &[u8], i: usize) -> Result<u16> {
	let b = d.get(i..i + 2).ok_or(tr("шрифт обрывается", "the font is cut off"))?;
	Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(d: &[u8], i: usize) -> Result<u32> {
	let b = d.get(i..i + 4).ok_or(tr("шрифт обрывается", "the font is cut off"))?;
	Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub fn read(d: &[u8]) -> Result<Font> {
	if d.get(..2) != Some(&[1, 1]) {
		return Err(tr("не шрифт .itf (нет 01 01 в начале)", "not an .itf font (no 01 01 at the start)").into());
	}
	let cell = u16_at(d, 2)?;
	let slots = u32_at(d, 8)? as usize;
	let mut glyphs = Vec::new();
	for i in 0..slots {
		let code = u32_at(d, 0x40 + 8 * i)?;
		if code == EMPTY {
			continue;
		}
		let at = u32_at(d, 0x44 + 8 * i)? as usize;
		let w = u16_at(d, at)?;
		let h = u16_at(d, at + 2)?;
		let n = w as usize * h as usize;
		let raw = d.get(at + 12..at + 12 + n.div_ceil(2)).ok_or(tr("буква за концом файла", "a letter past the end of the file"))?;
		let pix = (0..n).map(|k| (raw[k / 2] >> (4 * (k % 2))) & 15).collect();
		glyphs.push(Glyph {
			code,
			w,
			h,
			y: u16_at(d, at + 4)? as i16,
			x: u16_at(d, at + 6)? as i16,
			adv: u16_at(d, at + 8)? as i16,
			flag: u16_at(d, at + 10)?,
			pix,
		});
	}
	glyphs.sort_by_key(|g| g.code);
	if glyphs.windows(2).any(|w| w[0].code == w[1].code) {
		return Err(tr("в шрифте код повторяется", "a code repeats in the font").into());
	}
	let mut offs: Vec<usize> = (0..slots).filter_map(|i| Some((u32_at(d, 0x40 + 8 * i).ok()?, u32_at(d, 0x44 + 8 * i).ok()? as usize))).filter(|(c, _)| *c != EMPTY).map(|(_, o)| o).collect();
	offs.sort_unstable();
	let packed = offs.windows(2).all(|w| {
		let (ww, hh) = (u16_at(d, w[0]).unwrap_or(0) as usize, u16_at(d, w[0] + 2).unwrap_or(0) as usize);
		w[1] == w[0] + 12 + (ww * hh).div_ceil(2)
	});
	let align = if !packed && offs.iter().all(|o| o % 4 == 0) { 4 } else { 1 };
	Ok(Font { cell, glyphs, align })
}

fn tree(codes: &[u32]) -> (Vec<u32>, u32) {
	let mut k = 0;
	while (1usize << k) - 1 < codes.len() {
		k += 1;
	}
	let size = (1usize << k) - 1;
	let mut out = vec![EMPTY; size];
	let mut stack = vec![(0usize, 0usize, 0u32)];
	while let Some((i, lo, depth)) = stack.pop() {
		if i >= size {
			continue;
		}
		let r = lo + (1usize << (k - depth - 1)) - 1;
		if let Some(&c) = codes.get(r) {
			out[i] = c;
		}
		stack.push((2 * i + 1, lo, depth + 1));
		stack.push((2 * i + 2, r + 1, depth + 1));
	}
	while out.last() == Some(&EMPTY) {
		out.pop();
	}
	(out, k)
}

impl Font {
	pub fn write(&self) -> Result<Vec<u8>> {
		let codes: Vec<u32> = self.glyphs.iter().map(|g| g.code).collect();
		if codes.windows(2).any(|w| w[0] >= w[1]) {
			return Err(tr("буквы шрифта не по возрастанию кода", "the font letters are not in ascending code order").into());
		}
		let (table, k) = tree(&codes);
		let mut out = vec![0u8; 0x40 + 8 * table.len()];
		out[0] = 1;
		out[1] = 1;
		out[2..4].copy_from_slice(&self.cell.to_le_bytes());
		out[4..8].copy_from_slice(&u32::try_from(codes.len())?.to_le_bytes());
		out[8..12].copy_from_slice(&u32::try_from(table.len())?.to_le_bytes());
		out[12..16].copy_from_slice(&k.to_le_bytes());
		let mut at_of = std::collections::HashMap::new();
		for g in &self.glyphs {
			if g.pix.len() != g.w as usize * g.h as usize || g.pix.iter().any(|&p| p > 15) {
				return Err(lformat!("буква U+{:04X}: точки не по размеру или ярче 15", "letter U+{:04X}: pixels of the wrong size or brighter than 15", g.code).into());
			}
			let mut rec = Vec::with_capacity(12 + g.pix.len().div_ceil(2));
			for v in [g.w, g.h, g.y as u16, g.x as u16, g.adv as u16, g.flag] {
				rec.extend_from_slice(&v.to_le_bytes());
			}
			for p in g.pix.chunks(2) {
				rec.push(p[0] | p.get(1).map_or(0, |b| b << 4));
			}
			while !out.len().is_multiple_of(self.align.max(1) as usize) {
				out.push(0);
			}
			at_of.insert(g.code, u32::try_from(out.len())?);
			out.extend_from_slice(&rec);
		}
		for (i, c) in table.iter().enumerate() {
			out[0x40 + 8 * i..0x44 + 8 * i].copy_from_slice(&c.to_le_bytes());
			let at = if *c == EMPTY { 0 } else { at_of[c] };
			out[0x44 + 8 * i..0x48 + 8 * i].copy_from_slice(&at.to_le_bytes());
		}
		Ok(out)
	}

	fn grid(&self) -> (u32, u32) {
		let w = self.glyphs.iter().map(|g| g.w).max().unwrap_or(1).max(1) as u32;
		let h = self.glyphs.iter().map(|g| g.h).max().unwrap_or(1).max(1) as u32;
		(w, h)
	}
}

const COLS: u32 = 64;

pub fn export(f: &Font) -> Result<(Vec<u8>, String)> {
	let (cw, ch) = f.grid();
	let cells = f.glyphs.iter().filter(|g| !g.pix.is_empty()).count() as u32;
	let rows = cells.div_ceil(COLS).max(1);
	let mut img = image::GrayImage::new(cw * COLS, ch * rows);
	let mut list = Vec::new();
	let mut n = 0u32;
	for g in &f.glyphs {
		let (cx, cy) = ((n % COLS) * cw, (n / COLS) * ch);
		if !g.pix.is_empty() {
			n += 1;
		}
		for (k, p) in g.pix.iter().enumerate() {
			let (x, y) = (k as u32 % g.w as u32, k as u32 / g.w as u32);
			img.put_pixel(cx + x, cy + y, image::Luma([p * 17]));
		}
		let ch = char::from_u32(g.code).filter(|c| !c.is_control()).map(String::from).unwrap_or_default();
		list.push(json!({
			"code": format!("U+{:04X}", g.code), "char": ch,
			"w": g.w, "h": g.h, "x": g.x, "y": g.y, "adv": g.adv, "flag": g.flag,
		}));
	}
	let mut png = Vec::new();
	img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageOutputFormat::Png)?;
	let mut v = json!({ "cell": f.cell, "grid": [cw, ch], "columns": COLS, "empty_no_cell": true, "glyphs": list });
	if f.align > 1 {
		v["align"] = json!(f.align);
	}
	let mut s = serde_json::to_string_pretty(&v)?;
	s.push('\n');
	Ok((png, s))
}

pub fn import(png: &[u8], json: &str) -> Result<Font> {
	let v: Value = serde_json::from_str(json)?;
	let num = |o: &Value, k: &str| o.get(k).and_then(Value::as_i64).ok_or_else(|| lformat!("в JSON нет числа «{k}»", "no number {k} in the JSON"));
	let cell = u16::try_from(num(&v, "cell")?)?;
	let grid = v.get("grid").and_then(Value::as_array).ok_or(tr("в JSON нет grid", "no grid in the JSON"))?;
	let (cw, ch) = (
		grid.first().and_then(Value::as_u64).ok_or("grid")? as u32,
		grid.get(1).and_then(Value::as_u64).ok_or("grid")? as u32,
	);
	let cols = num(&v, "columns")? as u32;
	let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)
		.map_err(|e| lformat!("не удалось прочитать PNG: {e}", "could not read the PNG: {e}"))?
		.to_luma8();
	let list = v.get("glyphs").and_then(Value::as_array).ok_or(tr("в JSON нет glyphs", "no glyphs in the JSON"))?;
	let mut glyphs = Vec::with_capacity(list.len());
	let skip_empty = v.get("empty_no_cell").and_then(Value::as_bool).unwrap_or(false);
	let mut n = 0usize;
	for o in list {
		let code = o.get("code").and_then(Value::as_str).ok_or(tr("у буквы нет code", "a letter has no code"))?;
		let code = u32::from_str_radix(code.trim_start_matches("U+"), 16).map_err(|_| lformat!("не код буквы: {code}", "not a letter code: {code}"))?;
		let (w, h) = (u16::try_from(num(o, "w")?)?, u16::try_from(num(o, "h")?)?);
		if w as u32 > cw || h as u32 > ch {
			return Err(lformat!("U+{code:04X}: буква больше клетки {cw}×{ch}", "U+{code:04X}: the letter is larger than the cell {cw}×{ch}").into());
		}
		let (cx, cy) = ((n as u32 % cols) * cw, (n as u32 / cols) * ch);
		if !skip_empty || (w > 0 && h > 0) {
			n += 1;
		}
		if (w == 0 || h == 0) && skip_empty {
		} else if cx + cw > img.width() || cy + ch > img.height() {
			return Err(lformat!("U+{code:04X}: клетка за краем картинки", "U+{code:04X}: the cell is past the edge of the image").into());
		}
		let mut pix = Vec::with_capacity(w as usize * h as usize);
		for y in 0..h as u32 {
			for x in 0..w as u32 {
				pix.push(((img.get_pixel(cx + x, cy + y)[0] as u32 + 8) / 17) as u8);
			}
		}
		glyphs.push(Glyph {
			code,
			w,
			h,
			x: i16::try_from(num(o, "x")?)?,
			y: i16::try_from(num(o, "y")?)?,
			adv: i16::try_from(num(o, "adv")?)?,
			flag: u16::try_from(num(o, "flag")?)?,
			pix,
		});
	}
	glyphs.sort_by_key(|g| g.code);
	let align = v.get("align").and_then(Value::as_u64).unwrap_or(1) as u32;
	Ok(Font { cell, glyphs, align })
}

pub fn build(orig: &[u8], f: &Font) -> Result<Vec<u8>> {
	if read(orig).is_ok_and(|o| &o == f) {
		return Ok(orig.to_vec());
	}
	f.write()
}

pub fn looks_like(src: &str) -> bool {
	let t = src.trim_start_matches('\u{FEFF}').trim_start();
	t.starts_with('{') && t.contains("\"glyphs\"") && t.contains("\"cell\"")
}

pub fn decompile(d: &[u8]) -> std::result::Result<(Vec<u8>, String), String> {
	let f = read(d).map_err(|e| e.to_string())?;
	let (png, json) = export(&f).map_err(|e| e.to_string())?;
	let back = import(&png, &json).map_err(|e| lformat!("внутренняя ошибка проверки: {e}", "internal check error: {e}"))?;
	if back.write().map_err(|e| e.to_string())? != d {
		let mut same = f.clone();
		same.align = back.align;
		if back != same {
			return Err(tr("шрифт собирается иначе, чем в игре — разбирать нельзя", "the font builds differently than in the game: it cannot be decompiled").into());
		}
	}
	Ok((png, json))
}

pub fn compile(png: &[u8], json: &str) -> std::result::Result<Vec<u8>, String> {
	import(png, json).and_then(|f| f.write()).map_err(|e| e.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codes {
	Unicode,
	SjisRu,
}

const UPPER: &str = "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ";
const LOWER: &str = "абвгдеёжзийклмнопрстуфхцчшщъыь";

fn sjis_ru(c: char) -> Option<u32> {
	if let Some(i) = UPPER.chars().position(|u| u == c) {
		return Some(0xFF61 + i as u32);
	}
	if let Some(i) = LOWER.chars().position(|u| u == c) {
		return Some(0xFF61 + 33 + i as u32);
	}
	match c {
		'э' => Some(0x60),
		'ю' => Some(0x5E),
		'я' => Some(0x5F),
		_ => None,
	}
}

pub fn add_ttf(f: &mut Font, ttf: &[u8], chars: &str, codes: Codes) -> Result<usize> {
	let h = f.glyphs.iter().find(|g| g.code == 'H' as u32).ok_or(tr("в шрифте нет буквы H — не по чему подобрать размер", "the font has no letter H: nothing to match the size by"))?;
	let (cap, base, flag) = (h.h as f32, h.y as i32 + h.h as i32, h.flag);
	let list = crate::ttf_glyphs::chars_of(ttf, chars)?;
	if list.is_empty() {
		return Err(tr("в .ttf нет ни одной нужной буквы", "the .ttf has none of the needed letters").into());
	}
	let rs = crate::ttf_glyphs::rasterize(ttf, &list, cap)?;
	for r in &rs {
		let c = char::from_u32(r.code).unwrap_or(' ');
		let code = match codes {
			Codes::SjisRu => sjis_ru(c).unwrap_or(r.code),
			Codes::Unicode => r.code,
		};
		let (w, hh) = if r.w == 0 { (1, 1) } else { (r.w, r.h) };
		let pix = if r.w == 0 { vec![0] } else { r.cov.iter().map(|&k| ((k as u32 + 8) / 17) as u8).collect() };
		let left = r.left.max(0);
		let g = Glyph {
			code,
			w: u16::try_from(w)?,
			h: u16::try_from(hh)?,
			y: i16::try_from((base + r.top).max(0))?,
			x: i16::try_from(left)?,
			adv: i16::try_from((r.adv - left).max(1))?,
			flag,
			pix,
		};
		match f.glyphs.binary_search_by_key(&code, |g| g.code) {
			Ok(i) => f.glyphs[i] = g,
			Err(i) => f.glyphs.insert(i, g),
		}
	}
	Ok(rs.len())
}

pub fn ttf_files(font: &std::path::Path, ttf: &std::path::Path, chars: &str, codes: Codes) -> std::result::Result<(std::path::PathBuf, usize), String> {
	let ext = font.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
	let mut fnt = if ext == "json" {
		let png = std::fs::read(font.with_extension("png")).map_err(|e| lformat!("рядом нет {}: {e}", "{} is not next to it: {e}", font.with_extension("png").display()))?;
		let json = std::fs::read_to_string(font).map_err(|e| format!("{}: {e}", font.display()))?;
		import(&png, &json).map_err(|e| e.to_string())?
	} else {
		read(&std::fs::read(font).map_err(|e| format!("{}: {e}", font.display()))?).map_err(|e| e.to_string())?
	};
	let data = std::fs::read(ttf).map_err(|e| format!("{}: {e}", ttf.display()))?;
	let n = add_ttf(&mut fnt, &data, chars, codes).map_err(|e| e.to_string())?;
	let stem = font.file_stem().unwrap_or_default().to_string_lossy().into_owned();
	let out = font.with_file_name(format!("{stem}_ttf.itf"));
	let wr = |p: &std::path::Path, d: &[u8]| std::fs::write(p, d).map_err(|e| format!("{}: {e}", p.display()));
	wr(&out, &fnt.write().map_err(|e| e.to_string())?)?;
	let (png, json) = export(&fnt).map_err(|e| e.to_string())?;
	wr(&out.with_extension("png"), &png)?;
	wr(&out.with_extension("json"), json.as_bytes())?;
	Ok((out, n))
}
