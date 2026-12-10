use std::borrow::Cow;
use std::collections::HashMap;

use image::{GrayImage, Rgba, RgbaImage};

use gospel::read::{Reader, Le as _};
use gospel::write::{Writer, Le as _};
use bzip::{decompress_ed7 as decompress, compress_ed7 as compress};
use crate::util::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Itp {
	pub palette: Vec<Rgba<u8>>,
	pub image: GrayImage,
}

impl Itp {
	pub fn to_rgba(&self) -> RgbaImage {
		let mut image = RgbaImage::new(self.image.width(), self.image.height());
		for (p1, p2) in image.pixels_mut().zip(self.image.pixels()) {
			*p1 = self.palette[p2.0[0] as usize];
		}
		image
	}

	pub fn from_rgba(image: &RgbaImage, palette: Vec<Rgba<u8>>) -> Result<Self, Rgba<u8>> {
		let map = palette.iter().enumerate().map(|a| (a.1, a.0)).collect::<HashMap<_, _>>();
		let mut out = GrayImage::new(image.width(), image.height());
		for (a, b) in out.pixels_mut().zip(image.pixels()) {
			a.0[0] = *map.get(b).ok_or(*b)? as u8;
		}
		Ok(Itp {
			image: out,
			palette,
		})
	}
}

pub fn read(data: &[u8]) -> Result<Itp, Error> {
	match Reader::new(data).u32()? {
		1000 => read1000(data),
		1002 => read1002(data),
		1004 => read1004(data),
		1005 => read1005(data),
		1006 => read1006(data),
		_ => bail!("invalid itp type")
	}
}

pub fn read1000(data: &[u8]) -> Result<Itp, Error> {
	let mut f = Reader::new(data);
	f.check_u32(1000)?;
	let w = f.u32()? as usize;
	let h = f.u32()? as usize;
	let palette = read_palette(256, &mut f)?;
	let pixels = f.slice(w * h)?.to_owned();
	Ok(Itp { palette, image: image(w, h, pixels)? })
}

pub fn write1000(itp: &Itp) -> Result<Vec<u8>, Error> {
	let mut f = Writer::new();
	f.u32(1000);
	f.u32(itp.image.width());
	f.u32(itp.image.height());
	write_palette(&itp.palette, &mut f);
	f.slice(itp.image.as_raw());
	Ok(f.finish()?)
}

pub fn read1002(data: &[u8]) -> Result<Itp, Error> {
	let mut f = Reader::new(data);
	f.check_u32(1002)?;
	let w = f.u32()? as usize;
	let h = f.u32()? as usize;
	let palette = read_palette(256, &mut Reader::new(&decompress(&mut f)?))?;
	let pixels = decompress(&mut f)?;
	Ok(Itp { palette, image: image(w, h, pixels)? })
}

pub fn write1002(itp: &Itp) -> Result<Vec<u8>, Error> {
	let mut f = Writer::new();
	f.u32(1002);
	f.u32(itp.image.width());
	f.u32(itp.image.height());
	compress(&mut f, &{
		let mut g = Writer::new();
		write_palette(&itp.palette, &mut g);
		g.finish()?
	}, bzip::CompressMode::default());
	compress(&mut f, itp.image.as_raw(), bzip::CompressMode::default());
	Ok(f.finish()?)
}

pub fn read1004(data: &[u8]) -> Result<Itp, Error> {
	let mut f = Reader::new(data);
	f.check_u32(1004)?;
	let w = f.u32()? as usize;
	let h = f.u32()? as usize;
	let palette = read_palette(f.u32()?, &mut Reader::new(&decompress(&mut f)?))?;
	let mut pixels = decompress(&mut f)?;
	swizzle(&pixels.clone(), &mut pixels, [h/8, w/16, 8, 16], [0,2,1,3]);
	Ok(Itp { palette, image: image(w, h, pixels)? })
}

pub fn write1004(itp: &Itp) -> Result<Vec<u8>, Error> {
	let mut f = Writer::new();
	f.u32(1004);
	f.u32(itp.image.width());
	f.u32(itp.image.height());
	f.u32(itp.palette.len() as u32);
	compress(&mut f, &{
		let mut g = Writer::new();
		write_palette(&itp.palette, &mut g);
		g.finish()?
	}, bzip::CompressMode::default());
	let mut pixels = itp.image.as_raw().clone();
	let (w, h) = (itp.image.width() as usize, itp.image.height() as usize);
	swizzle(&pixels.clone(), &mut pixels, [h/8, 8, w/16, 16], [0,2,1,3]);
	compress(&mut f, &pixels, bzip::CompressMode::default());
	Ok(f.finish()?)
}

pub fn read1005(data: &[u8]) -> Result<Itp, Error> {
	fn nibbles(f: &mut Reader, out: &mut [u8]) -> Result<(), Error> {
		for i in 0..out.len()/2 {
			let x = f.u8()?;
			out[2*i] = x >> 4;
			out[2*i+1] = x & 15;
		}
		Ok(())
	}

	let mut f = Reader::new(data);
	f.check_u32(1005)?;

	let w = f.u32()? as usize;
	let h = f.u32()? as usize;

	let palette = {
		let pal_size = f.u32()?;
		let g = decompress(&mut f)?;
		let mut g = Reader::new(&g);
		let mut palette = Vec::with_capacity(pal_size as usize);
		let mut val = 0u32;
		for _ in 0..pal_size {
			val = val.wrapping_add(g.u32()?);
			palette.push(Rgba(u32::to_le_bytes(val)));
		}
		palette
	};

	let size = f.u32()? as usize;
	let mut d = decompress(&mut f)?;
	ensure!(d.len() == size, "wrong decompressed size");

	let mut ncolors = vec![0; (h/8)*(w/16)];
	nibbles(&mut Reader::new(&d), &mut ncolors)?;
	for a in &mut ncolors {
		if *a != 0 {
			*a += 1;
		}
	}
	let totalcolors = 1 + ncolors.iter().map(|a| *a as usize).sum::<usize>();
	let need = ncolors.len() / 2 + totalcolors + ncolors.iter().filter(|&&a| a != 0).count() * 64;
	if d.len() < need {
		d.resize(need, 0);
	}
	let mut g = Reader::new(&d);
	g.slice(ncolors.len() / 2)?;

	let all = g.slice(totalcolors)?;
	let mut cpos = 0;

	let mut pixels = Vec::with_capacity(h*w);
	for ncolors in ncolors {
		let mut chunk = [0; 8*16];
		if ncolors != 0 {
			nibbles(&mut g, &mut chunk)?;
			ensure!(chunk.iter().all(|&a| cpos + (a as usize) < all.len()), "itp1005: color index out of range");
			chunk = chunk.map(|a| all[cpos + a as usize]);
			cpos += ncolors as usize;
		}
		pixels.extend(chunk);
	}

	swizzle(&pixels.clone(), &mut pixels, [h/8, w/16, 8, 16], [0,2,1,3]);
	Ok(Itp { palette, image: image(w, h, pixels)? })
}

pub fn read1006(data: &[u8]) -> Result<Itp, Error> {
	let mut f = Reader::new(data);
	f.check_u32(1006)?;
	let size = f.u32()? as usize;
	f.check(b"CCPI")?;
	// usually 7, but 6 in a few of 3rd Evo's.
	// Those files all seem to be single-colored squares, so they're not very interesting.
	let _unk1 = f.u16()?;
	let pal_size = f.u16()?;
	let cw = 1 << f.u8()? as usize;
	let ch = 1 << f.u8()? as usize;
	let w = f.u16()? as usize;
	let h = f.u16()? as usize;
	let flags = f.u16()?;

	ensure!(cw >= 2 && ch >= 2 && w > 0 && h > 0 && w.is_multiple_of(2) && h.is_multiple_of(2), "invalid chunk size");

	let data = if flags & 0x8000 != 0 {
		let d = decompress_upto(&mut f, size - 16)?;
		ensure!(d.len() == size - 16, "invalid ccpi size");
		Cow::Owned(d)
	} else {
		Cow::Borrowed(f.slice(size-16)?)
	};
	let mut g = Reader::new(&data);

	// These two bits seem to always be used together
	let palette = if flags & 0x0300 == 0 {
		read_palette(pal_size as u32, &mut g)?
	} else {
		while g.u8()? != 0 { } // String containing the containing itc's filename
		Vec::new()
	};

	let mut pixels = vec![0u8; w*h];
	let mut chunk = Vec::with_capacity(cw*ch);
	let mut tiles = Vec::with_capacity(256);
	for (y0, x0) in (0..h).step_by(ch).flat_map(|y| (0..w).step_by(cw).map(move |x| (y, x))) {
		let (bw, bh) = (cw.min(w - x0), ch.min(h - y0));
		tiles.clear();
		let n = g.u8()? as usize;
		for _ in 0..n {
			tiles.push(g.array::<4>()?);
		}
		for i in n..(n*2).min(256) {
			let [a,b,c,d] = tiles[i-n];
			tiles.push([b,a,d,c]); // x-flip
		}
		for i in n*2..(n*4).min(256) {
			let [a,b,c,d] = tiles[i-n*2];
			tiles.push([c,d,a,b]); // y-flip
		}

		chunk.clear();
		let end = bw*bh;
		let mut last = 0;
		while chunk.len() < end {
			match g.u8()? {
				0xFF => for _ in 0..g.u8()? {
					chunk.extend(*tiles.get(last).ok_or_else(|| tile_error(last))?);
				},
				v => {
					last = v as usize;
					chunk.extend(*tiles.get(last).ok_or_else(|| tile_error(last))?)
				}
			}
		}
		ensure!(chunk.len() == end, "overshot when reading tile");
		let tw = bw / 2;
		for (t, tile) in chunk.chunks_exact(4).enumerate() {
			let (y, x) = (y0 + t / tw * 2, x0 + t % tw * 2);
			pixels[y*w + x] = tile[0];
			pixels[y*w + x + 1] = tile[1];
			pixels[(y+1)*w + x] = tile[2];
			pixels[(y+1)*w + x + 1] = tile[3];
		}
	}

	Ok(Itp { palette, image: image(w, h, pixels)? })
}

fn tile_error(i: usize) -> Error {
	Error::Invalid { error: format!("ccpi: tile {i} not defined"), backtrace: std::backtrace::Backtrace::capture() }
}

fn decompress_upto(f: &mut Reader, want: usize) -> Result<Vec<u8>, Error> {
	let csize = f.u32()? as usize;
	let start = f.pos();
	let usize = f.u32()? as usize;
	let mut out = Vec::with_capacity(usize);
	for _ in 1..f.u32()? {
		let Some(chunklen) = (f.u16()? as usize).checked_sub(2) else { bail!("ed7: bad chunk") };
		bzip::decompress_chunk(f.slice(chunklen)?, &mut out)?;
		f.check_u8(1)?;
	}
	f.check_u32(0x06000006)?;
	f.slice(3)?;
	ensure!(csize == f.pos() - start, "ed7: wrong compressed size");
	ensure!(out.len() == usize || (usize == want && out.len() > want), "ed7: wrong decompressed size");
	out.truncate(usize);
	Ok(out)
}

pub fn read_rgba32(data: &[u8]) -> Result<Option<(usize, usize, Vec<u8>)>, Error> {
	if data.len() < 12 || data[0] != 0x10 || data[1] != 0x08 {
		return Ok(None);
	}
	let mut f = Reader::new(data);
	f.slice(4)?;
	let w = f.u32()? as usize;
	let h = f.u32()? as usize;
	ensure!(w > 0 && h > 0 && w <= 8192 && h <= 8192, "itp rgba32: invalid size {w}x{h}");
	let mut px = Vec::with_capacity(w * h * 4);
	while !f.is_empty() {
		px.extend(decompress(&mut f)?);
	}
	ensure!(px.len() == w * h * 4, "itp rgba32: {} bytes instead of {}", px.len(), w * h * 4);
	for p in px.chunks_exact_mut(4) {
		p.swap(0, 2);
	}
	Ok(Some((w, h, px)))
}

pub(crate) fn read_palette(pal_size: u32, g: &mut Reader) -> Result<Vec<Rgba<u8>>, Error> {
	let mut palette = Vec::with_capacity(pal_size as usize);
	for _ in 0..pal_size {
		palette.push(Rgba(g.array()?));
	}
	Ok(palette)
}

pub(crate) fn write_palette(pal: &[Rgba<u8>], g: &mut Writer) {
	for p in pal {
		g.array(p.0);
	}
}

#[test]
fn test() -> Result<(), Box<dyn std::error::Error>> {
	let d = read1000(&std::fs::read("../data/ao-evo/data/minigame/m02_0001.itp")?)?;
	assert!(read1000(&write1000(&d)?)? == d);
	d.to_rgba().save("/tmp/itp0.png")?;

	let d = read1002(&std::fs::read("../data/zero-gf/data/minigame/m42_0002.itp")?)?;
	assert!(read1002(&write1002(&d)?)? == d);
	d.to_rgba().save("/tmp/itp2.png")?;

	let d = read1004(&std::fs::read("../data/ao-evo/data/visual/c_vis600.itp")?)?;
	assert!(read1004(&write1004(&d)?)? == d);
	d.to_rgba().save("/tmp/itp4.png")?;

	let d = read1005(&std::fs::read("../data/zero-gf/data/minigame/m02_0002.itp")?)?;
	d.to_rgba().save("/tmp/itp5.png")?;

	let d = read1006(&std::fs::read("../data/zero-gf/data/cooking/cook04.itp")?)?;
	d.to_rgba().save("/tmp/itp6.png")?;

	Ok(())
}
