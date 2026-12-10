//! Comparison of the original and translated Zero / Azure files: scenes (.json from CrossbellTool or the game's .bin)
//! and tables (.xlsx from CrossbellTool or the game's ._dt).
//!
//! Lines are matched like this:
//! - scenes: by the "template" of the script line, aligned as in diff, so an extra or missing line doesn't shift the others;
//! - tables: by ID.
//!
//! Сравнение английских и русских файлов Zero / Azure: сцены (.json CrossbellTool или .bin игры)
//! и таблицы (.xlsx CrossbellTool или ._dt игры).
//!
//! Строки сопоставляются так:
//! - сцены: по «шаблону» строки скрипта — выравнивание как в diff, поэтому лишняя или пропущенная
//! строка не сбивает остальные;
//! - таблицы: по ID.

#[allow(unused_imports)]
use crate::{leprintln, lformat, lprintln};
#[allow(unused_imports)]
use crate::lang::tr;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// 0: no game chosen; 1: Trails from Zero; 2: Trails to Azure.
///
/// 0 — игра не выбрана; 1 — Trails from Zero; 2 — Trails to Azure.
static ED7: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Zero / Azure mode: scena_us scenarios (.json from CrossbellTool or the game's .bin), text_us tables (.xlsx or ._dt).
///
/// Режим Zero/Azure: сценарии scena_us (.json CrossbellTool или .bin игры), таблицы text_us (.xlsx или ._dt).
pub fn set_ed7(t: Option<crate::crossbell::scena::Title>) {
	let v = match t {
		None => 0,
		Some(crate::crossbell::scena::Title::Zero) => 1,
		Some(crate::crossbell::scena::Title::Azure) => 2,
	};
	ED7.store(v, std::sync::atomic::Ordering::Relaxed);
}

pub fn ed7() -> Option<crate::crossbell::scena::Title> {
	match ED7.load(std::sync::atomic::Ordering::Relaxed) {
		1 => Some(crate::crossbell::scena::Title::Zero),
		2 => Some(crate::crossbell::scena::Title::Azure),
		_ => None,
	}
}

#[derive(Clone, Debug, Default)]
pub struct Side {
	pub text: String,
	pub path: PathBuf,
	/// line number in the file (from 1), to open it in Notepad++
	///
	/// номер строки в файле (с 1), чтобы открыть в Notepad++
	pub line: usize,
	pub name: String,
	pub tag: String,
}

#[derive(Clone, Debug)]
pub struct Pair {
	/// file key: scena/a0000.json, table_eng/t_item.xlsx, multilanguage/message_en.yaml
	///
	/// ключ файла: scena/a0000.json, table_eng/t_item.xlsx, multilanguage/message_en.yaml
	pub file: String,
	/// where in the file: line number / table ID / yaml key
	///
	/// где в файле: номер реплики / ID таблицы / ключ yaml
	pub id: String,
	pub en: Option<Side>,
	pub ru: Option<Side>,
	/// text without tags in lowercase, for the search
	///
	/// текст без тегов в нижнем регистре — для поиска
	pub en_key: String,
	pub ru_key: String,
	/// a service name (TXT_SAVE_NIGHTMARE, chr0000_c15): there is text, but changing it breaks the script or the game;
	/// shown with a "DO NOT TOUCH" mark
	///
	/// служебное имя (TXT_SAVE_NIGHTMARE, chr0000_c15): текст есть, но его правка сломает скрипт или игру —
	/// показывается с меткой «—НЕ ТРОГАТЬ—»
	pub service: bool,
	/// speaker of a scene line: the character ID from system[5,6](ID, …)
	///
	/// говорящий в реплике сцены: ID персонажа из system[5,6](ID, …)
	pub who: Option<u32>,
	/// speaker model set by the scene (chr_create / chr_change_skin); "~" at the start means not in this function
	///
	/// модель говорящего, заданная сценой (chr_create / chr_change_skin); «~» в начале — не в этой функции
	pub skin: String,
	/// speaker name set by the scene (chr_set_display_name), from the Russian file if there is one
	///
	/// имя говорящего, заданное сценой (chr_set_display_name), из русского файла, если есть
	pub shown: String,
	/// the line is spoken by "self" (65534): the function the line is in (TK_HARRY); by the t_npc tables it is an NPC's talk function
	///
	/// говорит «сам» (65534): функция, в которой реплика (TK_HARRY) — по таблицам t_npc это функция разговора NPC
	pub func: String,
}

#[derive(Default)]
pub struct Data {
	pub pairs: Vec<Pair>,
	/// file -> range of indices in pairs
	///
	/// файл -> диапазон индексов в pairs
	pub files: BTreeMap<String, (usize, usize)>,
	pub warnings: Vec<String>,
	/// the original and translated files seem to be from different games: the warning text
	///
	/// английские и русские файлы, похоже, из разных игр: текст предупреждения
	pub game_warning: Option<String>,
	pub names: [HashMap<u32, String>; 2],
	pub name_rows: [HashMap<u32, (PathBuf, usize)>; 2],
}

/// Removes <...> tags and {N} codes and turns line breaks into spaces or new lines.
///
/// Убирает теги <...>, коды {N} и превращает переносы в пробелы/строки.
pub fn clean(s: &str, keep_newlines: bool) -> String {
	clean_rec(s, keep_newlines, None)
}

pub fn clean_codes(s: &str, keep_newlines: bool) -> (String, Vec<(usize, String)>) {
	let mut codes = Vec::new();
	let t = clean_rec(s, keep_newlines, Some(&mut codes));
	(t, codes)
}

fn clean_rec(s: &str, keep_newlines: bool, mut rec: Option<&mut Vec<(usize, String)>>) -> String {
	let mut out = String::with_capacity(s.len());
	let mut chars = s.chars().peekable();
	while let Some(c) = chars.next() {
		match c {
			'<' => {
				let rest: String = chars.clone().take(41).collect();
				if let Some(p) = rest.find('>') {
					if let Some(r) = rec.as_deref_mut() {
						r.push((out.chars().count(), format!("<{}", &rest[..=p])));
					}
					for _ in 0..rest[..p].chars().count() + 1 {
						chars.next();
					}
				} else {
					out.push(c);
				}
			}
			'{' => {
				let rest: String = chars.clone().take(20).collect();
				if let Some(p) = rest.find('}') {
					let inner = &rest[..p];
					let ok = |x: char| x.is_ascii_alphanumeric() || x == '-' || (ed7().is_some() && (x == ' ' || x == '[' || x == ']' || x == '_'));
					if inner.chars().all(ok) && (!inner.is_empty() || ed7().is_some()) {
						if let Some(r) = rec.as_deref_mut() {
							r.push((out.chars().count(), format!("{{{inner}}}")));
						}
						for _ in 0..inner.chars().count() + 1 {
							chars.next();
						}
						continue;
					}
				}
				out.push(c);
			}
			'#' if ed7().is_some() && chars.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) => {
				let rest: String = chars.clone().take(14).collect();
				let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
				if rest.chars().nth(digits).map(|c| c.is_ascii_alphabetic()).unwrap_or(false) {
					if let Some(r) = rec.as_deref_mut() {
						r.push((out.chars().count(), format!("#{}", rest.chars().take(digits + 1).collect::<String>())));
					}
					for _ in 0..digits + 1 {
						chars.next();
					}
				} else {
					out.push(c);
				}
			}
			'#' if ed7().is_some() && chars.peek() == Some(&'N') => {
				chars.next();
				if let Some(r) = rec.as_deref_mut() {
					r.push((out.chars().count(), "#N".to_string()));
				}
			}
			'\n' => out.push(if keep_newlines { '\n' } else { ' ' }),
			'\r' => {}
			'㈱' if ed7().is_some() => out.push('♥'),
			'㍉' if ed7().is_some() => out.push('è'),
			_ => out.push(c),
		}
	}
	let t = out.trim();
	if let Some(r) = rec {
		let lead = out[..out.len() - out.trim_start().len()].chars().count();
		let n = t.chars().count();
		for c in r.iter_mut() {
			c.0 = c.0.saturating_sub(lead).min(n);
		}
	}
	t.to_string()
}

/// Search key: lowercase, the Cyrillic yo = ye.
///
/// Ключ для поиска: нижний регистр, ё = е.
pub fn search_key(s: &str) -> String {
	fold(&clean(s, false).to_lowercase()).replace('…', "...")
}

/// Cyrillic yo = ye, Latin without diacritics (Agnès = Agnes).
///
/// ё = е, латиница без диакритики (Agnès = Agnes).
fn fold(s: &str) -> String {
	s.chars()
		.filter(|&c| c != '\u{301}' && c != '\u{300}')
		.map(|c| match c {
			'ё' => 'е',
			'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
			'è' | 'é' | 'ê' | 'ë' => 'e',
			'ì' | 'í' | 'î' | 'ï' => 'i',
			'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
			'ù' | 'ú' | 'û' | 'ü' => 'u',
			'ç' => 'c',
			'ñ' => 'n',
			'ÿ' => 'y',
			'─' | '—' | '–' | '‒' | '―' | '‐' | '‑' | '−' => '-',
			'«' | '»' | '“' | '”' | '„' | '‟' | '\'' | '‘' | '’' => '"',
			'\u{a0}' | '\u{2009}' | '\u{202f}' => ' ',
			c => c,
		})
		.collect()
}

/// One line of a file: (template for matching, label, text, line number)
///
/// Одна строка файла: (шаблон для сопоставления, подпись, текст, номер строки)
#[derive(Default)]
struct Item {
	key: String,
	id: String,
	text: String,
	line: usize,
	/// speaker model, if the scene set it (not used for Zero / Azure)
	///
	/// модель говорящего, если сцена её задала (у Zero / Azure не используется)
	skin: String,
	/// speaker name set by the scene (chr_set_display_name)
	///
	/// имя говорящего, заданное сценой (chr_set_display_name)
	shown: String,
	name: String,
	tag: String,
}

/// Speaker from a line key: "function|system[5,6](6, …)#0" -> 6.
///
/// Говорящий по ключу реплики: «функция|system[5,6](6, …)#0» -> 6.
fn speaker_of(key: &str) -> Option<u32> {
	key.split_once('|')?.1.strip_prefix("system[5,6](")?.split(',').next()?.trim().parse().ok()
}

/// Table of two numbers per line ("portraits.tsv": character ID -> atlas cell; "active_voice.tsv": record -> ID).
/// Other columns (a file name) and unreadable lines are skipped.
///
/// Таблица из двух чисел в строке («portraits.tsv»: ID персонажа -> клетка атласа; «active_voice.tsv»: запись -> ID).
/// Остальные столбцы (имя файла) и непонятные строки пропускаются.
pub fn number_pairs(text: &str) -> std::collections::HashMap<u32, u32> {
	text.lines()
		.filter_map(|l| {
			let mut c = l.split('\t');
			Some((c.next()?.trim().parse().ok()?, c.next()?.trim().parse().ok()?))
		})
		.collect()
}

fn read_json(path: &Path) -> Result<Vec<Item>, String> {
	let src = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
	let v: serde_json::Value = serde_json::from_str(src.trim_start_matches('\u{feff}')).map_err(|e| lformat!("ошибка JSON: {e}", "JSON error: {e}"))?;
	if v.get("kiseki").and_then(|k| k.as_str()) == Some(crate::crossbell::scena_json::MAGIC) {
		let ctx = SceneCtx::of(path, &v);
		return Ok(read_ed7_json(&src, &v, true, &ctx));
	}
	Err(tr("не файл диалогов CrossbellTool", "not a CrossbellTool dialogue file").into())
}

/// Line numbers of the file that hold texts: the lines inside "text": [ ... ].
///
/// Номера строк файла, где стоят тексты: строки внутри "text": [ ... ].
fn text_lines(src: &str) -> Vec<usize> {
	let mut out = Vec::new();
	let mut in_text = false;
	for (n, l) in src.lines().enumerate() {
		let t = l.trim();
		if in_text {
			if t.starts_with(']') {
				in_text = false;
			} else if t.starts_with('"') {
				out.push(n + 1);
			}
		} else if let Some(rest) = t.strip_prefix("\"text\": [") {
			let rest = rest.trim();
			if rest.is_empty() {
				in_text = true;
			} else if rest.starts_with('"') {
				let n_items = serde_json::from_str::<Vec<serde_json::Value>>(&format!("[{}", rest.trim_end_matches(','))).map(|v| v.len()).unwrap_or(1);
				out.extend(std::iter::repeat_n(n + 1, n_items));
			}
		}
	}
	out
}

#[derive(Default)]
struct Busts {
	img: HashMap<String, u32>,
	shown: Vec<String>,
}

impl Busts {
	fn command(&mut self, l: &str) {
		let mut w = l.split_whitespace();
		let (cmd, slot) = (w.next().unwrap_or(""), w.next().unwrap_or("").to_string());
		if !slot.starts_with("vis[") {
			return;
		}
		match cmd {
			"VisShow" => {
				self.shown.retain(|x| x != &slot);
				let face = l.rsplit_once("\"bu").and_then(|(_, r)| r.strip_suffix(".itp\"")).and_then(|n| n.parse::<u32>().ok()).map(|n| n / 100 * 100);
				match face {
					Some(f) => {
						self.img.insert(slot.clone(), f);
						let alpha = l.split_whitespace().rev().nth(2).and_then(|c| c.strip_prefix("0x")).and_then(|c| u32::from_str_radix(c, 16).ok()).map(|c| c >> 24);
						if alpha.is_some_and(|a| a > 0) {
							self.shown.push(slot);
						}
					}
					None => {
						self.img.remove(&slot);
					}
				}
			}
			"VisSet" if w.next() == Some("3") => {
				let alpha = w.next().and_then(|c| c.strip_prefix("0x")).and_then(|c| u32::from_str_radix(c, 16).ok()).map(|c| c >> 24);
				self.shown.retain(|x| x != &slot);
				if alpha.is_some_and(|a| a > 0) && self.img.contains_key(&slot) {
					self.shown.push(slot);
				}
			}
			_ => {}
		}
	}
	fn face(&self) -> Option<u32> {
		self.shown.last().and_then(|s| self.img.get(s)).copied()
	}
}

fn has_face(text: &str) -> bool {
	let b = text.as_bytes();
	(0..b.len()).any(|i| {
		b[i] == b'#' && {
			let d = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
			d > 0 && b.get(i + 1 + d) == Some(&b'F')
		}
	})
}

/// Zero / Azure dialogues (CrossbellTool JSON): objects { "line": "TextTalk name[3]", "text": [...] } with nested "body".
///
/// Диалоги Zero/Azure (JSON CrossbellTool): объекты { "line": "TextTalk name[3]", "text": [...] }, вложенные "body".
fn read_ed7_json(src: &str, v: &serde_json::Value, with_lines: bool, ctx: &SceneCtx) -> Vec<Item> {
	let lines = if with_lines { text_lines(src) } else { Vec::new() };
	let mut out = Vec::new();
	let mut k = 0usize;
	let mut n = 0usize;
	let mut shown: HashMap<String, String> = ctx.npc.clone();
	let mut cur_fn: Option<u32> = None;
	#[allow(clippy::too_many_arguments)]
	fn go(a: &[serde_json::Value], out: &mut Vec<Item>, k: &mut usize, n: &mut usize, lines: &[usize], shown: &mut HashMap<String, String>, ctx: &SceneCtx, cur_fn: &mut Option<u32>, vis: &mut Busts) {
		for it in a {
			if let Some(l) = it.as_str() {
				vis.command(l);
			}
			if let Some(r) = it.as_str().and_then(|l| l.strip_prefix("CharSetName ")) {
				if let Some((actor, q)) = r.split_once(' ')
					&& let Some(nm) = q.trim().strip_prefix('"').and_then(|q| q.strip_suffix('"'))
					&& !nm.trim().is_empty()
				{
					shown.insert(actor.to_string(), nm.to_string());
				}
				continue;
			}
			let Some(o) = it.as_object() else { continue };
			let line = o.get("line").and_then(|l| l.as_str()).unwrap_or("");
			if let Some(f) = fn_index(line) {
				*cur_fn = Some(f);
			}
			if let Some(actor) = line.strip_prefix("npc ").and_then(|r| r.strip_suffix(':'))
				&& let Some(nm) = o.get("body").and_then(|b| b.as_array()).and_then(|b| b.iter().find_map(npc_name)) {
					shown.insert(actor.to_string(), nm);
				}
			if let Some(t) = o.get("text").and_then(|t| t.as_array()) {
				*n += 1;
				let names = (1..=9).take_while(|m| line.contains(&format!("${m}"))).count();
				let cmd = line.split_whitespace().next().unwrap_or("");
				let mut actor = line.split_whitespace().find(|w| w.starts_with("char[")).unwrap_or("").to_string();
				if actor.is_empty() && line.split_whitespace().nth(1) == Some("self") {
					actor = cur_fn.and_then(|f| ctx.talk.get(&f)).cloned().unwrap_or_default();
				}
				let quoted = || line.split_once('"').and_then(|(_, r)| r.split_once('"')).map(|(q, _)| q.to_string()).unwrap_or_default();
				let first = if names > 0 { t.first().and_then(|x| x.as_str()).unwrap_or("").to_string() } else { quoted() };
				if !first.is_empty() && !actor.is_empty() && cmd == "CharSetName" {
					shown.insert(actor.clone(), first.clone());
				}
				let chr = o.iter().find(|(k, _)| k.starts_with("CHR (")).and_then(|(_, v)| v.as_str()).map(str::to_string);
				let hero = line.split_whitespace().find_map(|w| w.strip_prefix("name[")?.strip_suffix(']')?.parse::<u32>().ok()).filter(|_| cmd == "TextTalk");
				let who = chr
					.or_else(|| (cmd == "TextTalkNamed" && !first.is_empty()).then(|| first.clone()))
					.or_else(|| shown.get(&actor).cloned())
					.or_else(|| hero.map(|h| format!("{HERO}{h}")))
					.unwrap_or_default();
				for (i, x) in t.iter().enumerate() {
					let ln = lines.get(*k).copied().unwrap_or(0);
					*k += 1;
					let (name, tag) = if i < names { (String::new(), lformat!("имя над окном · {cmd}", "name above the window · {cmd}")) } else { (who.clone(), String::new()) };
					let text = x.as_str().unwrap_or("").to_string();
					let skin = if i >= names && !has_face(&text) { vis.face().map(|f| format!("#{f:04}F")).unwrap_or_default() } else { String::new() };
					out.push(Item { key: format!("{line}#{i}"), id: lformat!("реплика {}", "line {}", *n), text, line: ln, name, tag, skin, ..Default::default() });
				}
			}
			if let Some(b) = o.get("body").and_then(|b| b.as_array()) {
				go(b, out, k, n, lines, shown, ctx, cur_fn, vis);
			}
		}
	}
	go(v.get("script").and_then(|s| s.as_array()).map(|a| a.as_slice()).unwrap_or(&[]), &mut out, &mut k, &mut n, &lines, &mut shown, ctx, &mut cur_fn, &mut Busts::default());
	out
}

/// Game scenario .bin, read directly without decompiling into a project.
///
/// Сценарий игры .bin (Zero/Azure) — читается напрямую, без декомпиляции в проект.
fn read_bin(path: &Path) -> Result<Vec<Item>, String> {
	let data = std::fs::read(path).map_err(|e| e.to_string())?;
	let first = ed7().unwrap_or(crate::crossbell::scena::Title::Zero);
	let json = crate::crossbell::scena::quick_json(first, &data).or_else(|e| crate::crossbell::scena::quick_json(first.other(), &data).map_err(|_| e))?;
	let v: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
	let ctx = SceneCtx::of(path, &v);
	Ok(read_ed7_json(&json, &v, false, &ctx))
}

fn bin_json(path: &Path) -> Option<serde_json::Value> {
	let data = std::fs::read(path).ok()?;
	let first = ed7().unwrap_or(crate::crossbell::scena::Title::Zero);
	let json = crate::crossbell::scena::quick_json(first, &data).or_else(|_| crate::crossbell::scena::quick_json(first.other(), &data)).ok()?;
	serde_json::from_str(&json).ok()
}

fn fn_index(line: &str) -> Option<u32> {
	line.strip_prefix("fn[")?.strip_suffix("]:")?.parse().ok()
}

#[derive(Default)]
struct SceneCtx {
	npc: HashMap<String, String>,
	talk: HashMap<u32, String>,
}

impl SceneCtx {
	fn of(path: &Path, v: &serde_json::Value) -> SceneCtx {
		let mut ctx = SceneCtx::default();
		let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()) else { return ctx };
		let host_stem = stem.rsplit_once('_').filter(|(_, d)| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).map(|(h, _)| h.to_string());
		let host_owned;
		let host = match &host_stem {
			Some(h) => {
				let ext = path.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
				let hp = path.with_file_name(format!("{h}.{ext}"));
				host_owned = if ext.eq_ignore_ascii_case("bin") {
					bin_json(&hp)
				} else {
					std::fs::read_to_string(&hp).ok().and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
				};
				match &host_owned {
					Some(h) => h,
					None => return ctx,
				}
			}
			None => v,
		};
		let Some(script) = host.get("script").and_then(|s| s.as_array()) else { return ctx };
		let mut part = if host_stem.is_none() { Some(0) } else { None };
		let mut npcs = Vec::new();
		for it in script {
			let Some(o) = it.as_object() else { continue };
			let line = o.get("line").and_then(|l| l.as_str()).unwrap_or("");
			let body = o.get("body").and_then(|b| b.as_array()).map(|b| b.as_slice()).unwrap_or(&[]);
			if line == "scena:" {
				for l in body.iter().filter_map(|x| x.as_str()) {
					let Some(r) = l.strip_prefix("scp ") else { continue };
					let Some((i, f)) = r.split_once(' ') else { continue };
					let f = f.trim_matches('"').rsplit('/').next().unwrap_or("").to_lowercase();
					if f.strip_suffix(".bin").unwrap_or(&f) == stem {
						part = i.parse().ok();
					}
				}
			} else if let Some(actor) = line.strip_prefix("npc ").and_then(|r| r.strip_suffix(':')) {
				if let Some(nm) = body.iter().find_map(npc_name) {
					ctx.npc.insert(actor.to_string(), nm);
				}
				let talk = body.iter().filter_map(|x| x.as_str()).find_map(|l| {
					let (a, b) = l.strip_prefix("talk fn[")?.strip_suffix(']')?.split_once(',')?;
					Some((a.trim().parse::<u32>().ok()?, b.trim().parse::<u32>().ok()?))
				});
				npcs.push((actor.to_string(), talk));
			}
		}
		if let Some(part) = part {
			for (actor, t) in npcs {
				if let Some((p, f)) = t && p == part {
					ctx.talk.entry(f).or_insert(actor);
				}
			}
		}
		ctx
	}
}

/// Game table ._dt.
///
/// Таблица игры ._dt (Zero/Azure).
fn read_dt(path: &Path) -> Result<Vec<Item>, String> {
	let data = std::fs::read(path).map_err(|e| e.to_string())?;
	let n = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
	let stem = n.split('.').next().unwrap_or(&n).to_string();
	Ok(crate::crossbell::dt::texts(&data, &stem)?.into_iter().map(|(id, key, text)| Item { key, id, text, line: 0, ..Default::default() }).collect())
}

fn read_xlsx(path: &Path) -> Result<Vec<Item>, String> {
	let book = std::fs::read(path).map_err(|e| e.to_string())?;
	Ok(crate::crossbell::dt::texts_xlsx(&book)?.into_iter().enumerate().map(|(n, (id, key, text))| Item { key, id, text: text.replace("\r\n", "\n"), line: n + 2, ..Default::default() }).collect())
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
	let Ok(rd) = std::fs::read_dir(dir) else { return };
	for e in rd.flatten() {
		let n = e.file_name().to_string_lossy().to_string();
		let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
		if is_dir {
			let l = n.to_lowercase();
			let ed7_skip = ed7().is_some() && (l.starts_with("map") || l.starts_with("visual") || l.starts_with("etc") || l.starts_with("movie") || l.starts_with("voice") || l.starts_with("bgm") || l.starts_with("chr") || l.starts_with("face") || l.starts_with("effect") || l.starts_with("battle") || l.starts_with("monster") || l == "test" || l.starts_with("system") || l.starts_with("savefile") || l.ends_with("shader") || l == "se");
			if ed7_skip || n == "_original" || n == "_extracted" || n.starts_with('.') || n.starts_with("_backup")
				|| ["asset_shader", "shader", "vfx", "model", "model_info", "image", "scene", "layout_pc", "layout_pc_eng", "system_pc"].contains(&l.as_str())
			{
				continue;
			}
			walk(&e.path(), out);
		} else {
			let l = n.to_lowercase();
			let ed7_raw = ed7().is_some() && (l.ends_with(".bin") || l.ends_with("._dt") || l.ends_with(".dt2"));
			if !n.starts_with("~$") && (l.ends_with(".json") || l.ends_with(".xlsx") || ed7_raw) {
				out.push(e.path());
			}
		}
	}
}

/// File key shared by the original and the translated version.
///
/// Ключ файла, общий для английской и русской версии.
fn file_key(rel: &str) -> Option<String> {
	let l = rel.to_lowercase().replace('\\', "/");
	if ed7().is_some() {
		let name = l.rsplit('/').next()?;
		let stem = name.split('.').next().unwrap_or(name);
		let dirs: Vec<&str> = l.split('/').collect();
		let dirs = &dirs[..dirs.len() - 1];
		if (name.ends_with(".json") || name.ends_with(".bin")) && dirs.iter().any(|d| d.starts_with("scena")) {
			return Some(format!("scena/{stem}"));
		}
		if (name.ends_with(".xlsx") || name.ends_with("._dt") || name.ends_with(".dt2")) && !stem.contains(' ') && crate::crossbell::dt::is_supported(stem) {
			return Some(format!("table/{}", stem.strip_suffix("_us").filter(|s| *s == "monsnote").unwrap_or(stem)));
		}
		return None;
	}
	None
}

/// Which text to take when one folder has both Japanese and English files, separately for the left and the right
/// column (chosen in the window when loading).
///
/// Какой текст брать, если в одной папке и японские, и английские файлы — для левой и правой колонки отдельно
/// (выбирается в окне при загрузке).
static PREFER_JP_LEFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PREFER_JP_RIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_prefer_jp(right: bool, on: bool) {
	(if right { &PREFER_JP_RIGHT } else { &PREFER_JP_LEFT }).store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn prefer_jp(right: bool) -> bool {
	(if right { &PREFER_JP_RIGHT } else { &PREFER_JP_LEFT }).load(std::sync::atomic::Ordering::Relaxed)
}

/// English file: the *_us folders (scena_us, text_us), monster notes monsnote_us.
///
/// Английский файл Zero / Azure: папки *_us (scena_us, text_us), заметки о монстрах monsnote_us.
fn is_us_path(l: &str) -> bool {
	l.contains("_us/") || l.contains("monsnote_us.")
}

/// The folder has both Japanese and English dialogues or tables with the same keys, so the user must choose which to show.
///
/// В папке есть и японские, и английские диалоги или таблицы с одинаковыми ключами — нужно спросить, какие показывать.
pub fn mixed_languages(dir: &Path) -> bool {
	let mut files = Vec::new();
	walk(dir, &mut files);
	let (mut jp, mut en) = (std::collections::HashSet::new(), std::collections::HashSet::new());
	for f in files {
		let rel = f.strip_prefix(dir).unwrap_or(&f).to_string_lossy().replace('\\', "/").to_lowercase();
		if rel.contains("data_backup/") {
			continue;
		}
		let Some(k) = file_key(&rel) else { continue };
		if is_us_path(&rel) { en.insert(k) } else { jp.insert(k) };
	}
	jp.iter().any(|k| en.contains(k))
}

/// All files of a folder by key. If a key occurs several times (for example the project has both the game and a mod),
/// the translation takes the file from the mods folder and the original the one not from mods.
///
/// Все файлы папки по ключам. Если один ключ встречается несколько раз (например, в проекте есть
/// и игра, и мод), выбирается: для русского — файл из папки mods, для английского — не из mods.
fn collect(dir: &Path, russian: bool) -> HashMap<String, Vec<PathBuf>> {
	let mut files = Vec::new();
	walk(dir, &mut files);

	let mut m: HashMap<String, Vec<PathBuf>> = HashMap::new();
	for f in files {
		let base = dir;
		let rel = f.strip_prefix(base).unwrap_or(&f).to_string_lossy().replace('\\', "/");
		if let Some(k) = file_key(&rel) {
			m.entry(k).or_default().push(f);
		}
	}
	for v in m.values_mut() {
		if russian {
			v.retain(|p| {
				let l = p.to_string_lossy().replace('\\', "/").to_lowercase();
				!l.contains("/_english/") && !l.contains("/data_backup/")
			});
		}
		if ed7().is_some() {
			v.sort_by_key(|p| {
				let l = p.to_string_lossy().replace('\\', "/").to_lowercase();
				let backup = l.contains("/data_backup/");
				let us = is_us_path(&l);
				let raw = l.ends_with(".bin") || l.ends_with("._dt") || l.ends_with(".dt2");
				((if russian { backup } else { !backup }) as u8, (us == prefer_jp(russian)) as u8, raw as u8)
			});
			continue;
		}
		v.sort_by_key(|p| {
			let l = p.to_string_lossy().replace('\\', "/").to_lowercase();
			let in_mods = l.contains("/mods/");
			let eng = l.contains("/_english/");
			if russian { (!in_mods) as u8 } else if eng { 0 } else if in_mods { 2 } else { 1 }
		});
	}
	m.retain(|_, v| !v.is_empty());
	m
}

/// Pairs of indices (original, translation) by matching keys: the longest common subsequence, with unmatched
/// pieces of equal length paired in order.
/// Alignment of a large scene by functions: blocks of consecutive lines of one function are matched by name
/// (the longest common subsequence of names), and the lines inside a pair of blocks with the usual `align`.
///
/// Пары индексов (en, ru) по совпадающим ключам — наибольшая общая подпоследовательность,
/// несовпавшие куски одинаковой длины сопоставляются по порядку.
/// Выравнивание большой сцены по функциям: блоки подряд идущих реплик одной функции сопоставляются по имени
/// (наибольшая общая подпоследовательность имён), реплики внутри пары блоков — обычным `align`.
fn align_by_func(a: &[Item], b: &[Item]) -> Vec<(Option<usize>, Option<usize>)> {
	fn blocks(v: &[Item]) -> Vec<(&str, usize, usize)> {
		let mut out: Vec<(&str, usize, usize)> = Vec::new();
		for (i, it) in v.iter().enumerate() {
			let f = it.key.split('|').next().unwrap_or("");
			match out.last_mut() {
				Some(l) if l.0 == f => l.2 = i + 1,
				_ => out.push((f, i, i + 1)),
			}
		}
		out
	}
	let (ba, bb) = (blocks(a), blocks(b));
	let (x, y) = (ba.len(), bb.len());
	let w = y + 1;
	let mut dp = vec![0u32; (x + 1) * w];
	for i in (0..x).rev() {
		for j in (0..y).rev() {
			dp[i * w + j] = if ba[i].0 == bb[j].0 { dp[(i + 1) * w + j + 1] + 1 } else { dp[(i + 1) * w + j].max(dp[i * w + j + 1]) };
		}
	}
	let mut out = Vec::new();
	let (mut i, mut j) = (0, 0);
	let one = |out: &mut Vec<(Option<usize>, Option<usize>)>, a0: usize, a1: usize, b0: usize, b1: usize| {
		if (a1 - a0) * (b1 - b0) > 30_000_000 {
			for k in 0..(a1 - a0).max(b1 - b0) {
				out.push(((a0 + k < a1).then_some(a0 + k), (b0 + k < b1).then_some(b0 + k)));
			}
		} else {
			out.extend(align(&a[a0..a1], &b[b0..b1]).into_iter().map(|(p, q)| (p.map(|p| a0 + p), q.map(|q| b0 + q))));
		}
	};
	while i < x || j < y {
		if i < x && j < y && ba[i].0 == bb[j].0 {
			one(&mut out, ba[i].1, ba[i].2, bb[j].1, bb[j].2);
			i += 1;
			j += 1;
		} else if j >= y || (i < x && dp[(i + 1) * w + j] >= dp[i * w + j + 1]) {
			out.extend((ba[i].1..ba[i].2).map(|k| (Some(k), None)));
			i += 1;
		} else {
			out.extend((bb[j].1..bb[j].2).map(|k| (None, Some(k))));
			j += 1;
		}
	}
	out
}

/// Leading tag of a line: "<k>", "<KR>"… (empty if the text doesn't start with a tag).
///
/// Ведущий тег реплики: «<k>», «<KR>»… (пусто, если текст начинается не с тега).
fn lead_tag(s: &str) -> &str {
	if s.starts_with('<') { s.split_inclusive('>').next().unwrap_or("") } else { "" }
}

fn align(a: &[Item], b: &[Item]) -> Vec<(Option<usize>, Option<usize>)> {
	let n = a.len();
	let m = b.len();
	let same = |i: usize, j: usize| a[i].key == b[j].key && lead_tag(&a[i].text) == lead_tag(&b[j].text);
	let mut pre = 0;
	while pre < n && pre < m && same(pre, pre) {
		pre += 1;
	}
	let mut suf = 0;
	while suf < n - pre && suf < m - pre && same(n - 1 - suf, m - 1 - suf) {
		suf += 1;
	}
	let (a1, b1) = (&a[pre..n - suf], &b[pre..m - suf]);
	let mut mid: Vec<(Option<usize>, Option<usize>)> = Vec::new();
	let (x, y) = (a1.len(), b1.len());
	if x * y > 30_000_000 {
		for (i, j) in align_by_func(a1, b1) {
			mid.push((i.map(|i| pre + i), j.map(|j| pre + j)));
		}
	} else if x > 0 || y > 0 {
		let w = y + 1;
		let (la, lb): (Vec<&str>, Vec<&str>) = (a1.iter().map(|t| lead_tag(&t.text)).collect(), b1.iter().map(|t| lead_tag(&t.text)).collect());
		let score = |i: usize, j: usize| -> u16 { if a1[i].key != b1[j].key { 0 } else if la[i] == lb[j] { 3 } else { 2 } };
		let mut dp = vec![0u16; (x + 1) * w];
		for i in (0..x).rev() {
			for j in (0..y).rev() {
				let s = score(i, j);
				let skip = dp[(i + 1) * w + j].max(dp[i * w + j + 1]);
				dp[i * w + j] = if s > 0 { skip.max(dp[(i + 1) * w + j + 1] + s) } else { skip };
			}
		}
		let (mut i, mut j) = (0, 0);
		let mut pend_a = Vec::new();
		let mut pend_b = Vec::new();
		let flush = |pa: &mut Vec<usize>, pb: &mut Vec<usize>, mid: &mut Vec<(Option<usize>, Option<usize>)>| {
			let k = pa.len().max(pb.len());
			for t in 0..k {
				mid.push((pa.get(t).map(|v| pre + v), pb.get(t).map(|v| pre + v)));
			}
			pa.clear();
			pb.clear();
		};
		while i < x || j < y {
			if i < x && j < y && score(i, j) > 0 && dp[i * w + j] == dp[(i + 1) * w + j + 1] + score(i, j) {
				flush(&mut pend_a, &mut pend_b, &mut mid);
				mid.push((Some(pre + i), Some(pre + j)));
				i += 1;
				j += 1;
			} else if j >= y || (i < x && dp[(i + 1) * w + j] >= dp[i * w + j + 1]) {
				pend_a.push(i);
				i += 1;
			} else {
				pend_b.push(j);
				j += 1;
			}
		}
		flush(&mut pend_a, &mut pend_b, &mut mid);
	}
	let mut out: Vec<(Option<usize>, Option<usize>)> = (0..pre).map(|i| (Some(i), Some(i))).collect();
	out.extend(mid);
	out.extend((0..suf).map(|k| (Some(n - suf + k), Some(m - suf + k))));
	out
}

fn read_any(path: &Path) -> Result<Vec<Item>, String> {
	let l = path.to_string_lossy().to_lowercase();
	if l.ends_with(".json") {
		read_json(path)
	} else if l.ends_with(".bin") {
		read_bin(path)
	} else if l.ends_with("._dt") || l.ends_with(".dt2") {
		read_dt(path)
	} else if l.ends_with(".xlsx") {
		read_xlsx(path)
	} else {
		Err(tr("неизвестный вид файла", "unknown kind of file").into())
	}
}

/// Loads and matches everything. `progress(done, total)`.
///
/// Загрузить и сопоставить всё. `progress(done, total)`.
pub fn load(en_dir: &Path, ru_dir: &Path, progress: &(dyn Fn(usize, usize) + Sync)) -> Data {
	load_cached(en_dir, ru_dir, progress, None)
}

/// The same with a cache in the `cache` folder: a file that hasn't changed (path, size and write time of both the
/// original and the translation) is not read and matched again. The cache is invalid after the program is rebuilt.
///
/// То же с кэшем в папке `cache`: файл, который не менялся (путь, размер, время записи — и английский, и русский),
/// не читается и не сопоставляется заново. Кэш недействителен после пересборки программы (другой exe).
pub fn load_cached(en_dir: &Path, ru_dir: &Path, progress: &(dyn Fn(usize, usize) + Sync), cache: Option<&Path>) -> Data {
	let cache_file = cache.map(|d| d.join(format!("{:016x}.bin", fnv64(format!("{}|{}|{}|{}{}", en_dir.display(), ru_dir.display(), ED7.load(std::sync::atomic::Ordering::Relaxed), prefer_jp(false) as u8, prefer_jp(true) as u8).as_bytes()))));
	let old: HashMap<String, cache::Entry> = cache_file.as_deref().and_then(cache::read).unwrap_or_default();

	let en = collect(en_dir, false);
	let ru = collect(ru_dir, true);
	let mut keys: Vec<String> = en.keys().chain(ru.keys()).cloned().collect();
	keys.sort();
	keys.dedup();
	let total = keys.len();
	let results: std::sync::Mutex<Vec<(String, cache::Entry)>> = std::sync::Mutex::new(Vec::new());
	let next = std::sync::atomic::AtomicUsize::new(0);
	let done = std::sync::atomic::AtomicUsize::new(0);
	let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
	std::thread::scope(|s| {
		for _ in 0..threads {
			s.spawn(|| loop {
				let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
				let Some(key) = keys.get(i) else { break };
				let (ep, rp) = (en.get(key).and_then(|v| v.first().cloned()), ru.get(key).and_then(|v| v.first().cloned()));
				let (se, sr) = (cache::sig(&ep), cache::sig(&rp));
				if let Some(c) = old.get(key).filter(|c| c.se == se && c.sr == sr) {
					results.lock().unwrap().push((key.clone(), c.clone()));
					let d = done.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
					progress(d, total);
					continue;
				}
				let (pairs, warn, stat) = pair_files(key, &ep, &rp, key.starts_with("table/"));
				results.lock().unwrap().push((key.clone(), cache::Entry { se, sr, pairs, warn, stat }));
				let d = done.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
				progress(d, total);
			});
		}
	});
	let mut res = results.into_inner().unwrap();
	res.sort_by(|a, b| a.0.cmp(&b.0));
	if let Some(f) = &cache_file {
		cache::write(f, &res);
	}
	let mut data = Data::default();
	let mut scenes: Vec<(usize, usize)> = Vec::new();
	for (k, e) in res {
		data.warnings.extend(e.warn);
		if let Some(s) = e.stat.filter(|_| !k.starts_with("table/")) {
			scenes.push(s);
		}
		if e.pairs.is_empty() {
			continue;
		}
		let s = data.pairs.len();
		data.pairs.extend(e.pairs);
		data.files.insert(k, (s, data.pairs.len()));
	}
	data.game_warning = game_mismatch(en_dir, ru_dir, &data, &scenes);
	let ((n0, r0), (n1, r1)) = (hero_names(&data, false), hero_names(&data, true));
	data.names = [n0, n1];
	data.name_rows = [r0, r1];
	data
}

pub const HERO: char = '\u{1}';

fn npc_name(v: &serde_json::Value) -> Option<String> {
	if let Some(s) = v.as_str() {
		let q = s.strip_prefix("name \"")?.strip_suffix('"')?;
		return (!q.trim().is_empty()).then(|| q.to_string());
	}
	let o = v.as_object()?;
	o.get("line")?.as_str()?.strip_prefix("name ")?;
	let t = o.get("text")?.as_array()?.first()?.as_str()?;
	(!t.trim().is_empty()).then(|| t.to_string())
}

pub fn hero_names(d: &Data, ru: bool) -> (HashMap<u32, String>, HashMap<u32, (PathBuf, usize)>) {
	let mut out = HashMap::new();
	let mut at = HashMap::new();
	let Some(&(a, b)) = d.files.get("table/t_name") else { return (out, at) };
	let rows = &d.pairs[a..b];
	fn side(p: &Pair, ru: bool) -> Option<&Side> {
		if ru { p.ru.as_ref() } else { p.en.as_ref() }
	}
	let Some(path) = rows.iter().find_map(|p| side(p, ru).map(|s| s.path.clone())) else { return (out, at) };
	if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xlsx")) {
		let ids = xlsx_name_ids(&path);
		let texts = std::fs::read(&path).ok().and_then(|b| crate::crossbell::dt::texts_xlsx(&b).ok()).unwrap_or_default();
		for (n, (sid, _, text)) in texts.into_iter().enumerate() {
			let Some(&id) = ids.get(&sid) else { continue };
			let t = clean(&text, false);
			if id != 999 && !t.is_empty() && !out.contains_key(&id) {
				out.insert(id, t);
				at.insert(id, (path.clone(), n + 2));
			}
		}
	} else if let Ok(bytes) = std::fs::read(&path) {
		for (id, n) in crate::crossbell::ed7save::names(&bytes) {
			if id != 999 {
				out.insert(id, clean(&n, false));
				at.insert(id, (path.clone(), 0));
			}
		}
	}
	(out, at)
}

fn xlsx_name_ids(path: &Path) -> HashMap<String, u32> {
	use calamine::{Reader, Xlsx};
	let mut out = HashMap::new();
	let Ok(mut wb) = calamine::open_workbook::<Xlsx<_>, _>(path) else { return out };
	let Ok(range) = wb.worksheet_range(crate::crossbell::dt::xlsx::DATA_SHEET) else { return out };
	for row in range.rows() {
		let Some(c) = row.first().map(|c| c.to_string()) else { continue };
		let Some(rest) = c.strip_prefix("@@@ d").and_then(|r| r.split_once(": ")).map(|x| x.1) else { continue };
		let mut w = rest.split_whitespace();
		let (Some(hex), Some(p)) = (w.next(), w.next()) else { continue };
		let (Some(s), true) = (p.strip_prefix("p16:"), hex.len() >= 4) else { continue };
		if let (Ok(lo), Ok(hi)) = (u8::from_str_radix(&hex[0..2], 16), u8::from_str_radix(&hex[2..4], 16)) {
			out.insert(s.to_string(), u16::from_le_bytes([lo, hi]) as u32);
		}
	}
	out
}

/// Translation check before building (CrossbellTool): pairs of (file path in the project, original, translated file),
/// the same as the error sections of the automatic checks (service codes, placeholders). Lines "file · where: what".
///
/// Проверка перевода перед сборкой (CrossbellTool): пары (путь файла в проекте, английский оригинал,
/// русский файл) — то же, что раздел «ошибка» автопроверок Сверки (служебные коды, подстановки). Строки «файл · где: что».
pub fn check_files(files: &[(String, PathBuf, PathBuf)]) -> Vec<String> {
	let mut d = Data::default();
	for (rel, en, ru) in files {
		let key = file_key(rel).unwrap_or_else(|| rel.clone());
		let (pairs, warn, _) = pair_files(&key, &Some(en.clone()), &Some(ru.clone()), key.starts_with("table/") || key.starts_with("multilanguage/"));
		d.warnings.extend(warn);
		let s = d.pairs.len();
		d.pairs.extend(pairs);
		d.files.insert(key, (s, d.pairs.len()));
	}
	let r = super::checks::run(&d);
	let mut out: Vec<String> = r
		.findings
		.iter()
		.filter(|f| super::checks::CATS[f.cat].2 == 0)
		.map(|f| match d.pairs.get(f.pair) {
			Some(p) => format!("{} · {}: {}", p.file, p.ru.as_ref().map_or(p.id.clone(), |s| lformat!("строка {}", "line {}", s.line)), f.what),
			None => f.what.clone(),
		})
		.collect();
	out.dedup();
	out
}
/// Matches the lines of one pair of files (original, translation): pairs, read errors, (lines, lines with a matching
/// command). by_id is for tables (by ID); otherwise by order and script commands.
///
/// Сопоставить строки одной пары файлов (английский, русский): пары, ошибки чтения, (реплик, с совпавшей командой).
/// by_id — таблицы: по ID, иначе — по порядку и командам скрипта.
fn pair_files(key: &str, ep: &Option<PathBuf>, rp: &Option<PathBuf>, by_id: bool) -> (Vec<Pair>, Vec<String>, Option<(usize, usize)>) {
	let mut warn = Vec::new();
	let mut rd = |p: &Option<PathBuf>| -> Vec<Item> {
		match p {
			Some(p) => read_any(p).unwrap_or_else(|e| {
				if !e.contains(tr("не файл диалогов", "not a dialogue file")) || std::env::var("KC_DEBUG").is_ok() {
					warn.push(format!("{}: {e}", p.display()));
				}
				Vec::new()
			}),
			None => Vec::new(),
		}
	};
	let a = rd(ep);
	let b = rd(rp);
	let mut pairs = Vec::new();
	let mut stat = None;
	if !(a.is_empty() && b.is_empty()) {
		let ali = if by_id {
			let mut pos: HashMap<&str, std::collections::VecDeque<usize>> = HashMap::new();
			for (i, x) in b.iter().enumerate() {
				pos.entry(x.key.as_str()).or_default().push_back(i);
			}
			let mut used = vec![false; b.len()];
			let mut v: Vec<(Option<usize>, Option<usize>)> = Vec::new();
			for (i, x) in a.iter().enumerate() {
				let j = pos.get_mut(x.key.as_str()).and_then(|q| q.pop_front());
				if let Some(j) = j {
					used[j] = true;
				}
				v.push((Some(i), j));
			}
			v.extend(used.iter().enumerate().filter(|(_, u)| !**u).map(|(j, _)| (None, Some(j))));
			v
		} else {
			align(&a, &b)
		};
		if !a.is_empty() && !b.is_empty() {
			let same = ali.iter().filter(|(i, j)| matches!((i, j), (Some(i), Some(j)) if a[*i].key == b[*j].key)).count();
			stat = Some((a.len().max(b.len()), same));
		}
		for (i, j) in ali {
			let e = i.map(|i| &a[i]);
			let r = j.map(|j| &b[j]);
			let service = match (e, r) {
				(Some(x), _) => identifier(&x.text),
				(None, Some(y)) => identifier(&y.text),
				(None, None) => continue,
			};
			let side = |x: &Item, p: &Option<PathBuf>| Side { text: x.text.clone(), path: p.clone().unwrap_or_default(), line: x.line, name: x.name.clone(), tag: x.tag.clone() };
			pairs.push(Pair {
				file: key.to_string(),
				id: r.or(e).map(|x| x.id.clone()).unwrap_or_default(),
				en_key: e.map(|x| search_key(&x.text)).unwrap_or_default(),
				ru_key: r.map(|x| search_key(&x.text)).unwrap_or_default(),
				en: e.map(|x| side(x, ep)),
				ru: r.map(|x| side(x, rp)),
				who: r.or(e).and_then(|x| speaker_of(&x.key)),
				skin: r.filter(|x| !x.skin.is_empty()).or(e).map(|x| x.skin.clone()).unwrap_or_default(),
				shown: r.filter(|x| !x.shown.is_empty()).or(e).map(|x| x.shown.clone()).unwrap_or_default(),
				func: r.or(e).filter(|x| speaker_of(&x.key) == Some(65534)).and_then(|x| x.key.split_once('|')).map(|x| x.0.to_string()).unwrap_or_default(),
				service,
			});
		}
	}
	(pairs, warn, stat)
}

fn fnv64(d: &[u8]) -> u64 {
	let mut h: u64 = 0xcbf29ce484222325;
	for &b in d {
		h ^= b as u64;
		h = h.wrapping_mul(0x100000001b3);
	}
	h
}

/// Load cache of the Compare program: by file key, the signatures of the original and translated files and the ready
/// pairs. A simple binary format of its own (length + bytes); a damaged cache or one from another build is silently ignored.
///
/// Кэш загрузки Сверки: по ключу файла — подписи английского и русского файла и готовые пары.
/// Свой простой двоичный формат (длина + байты); битый или от другой сборки программы — молча не используется.
mod cache {
	use super::{search_key, Pair, Side};
	use std::collections::HashMap;
	use std::path::{Path, PathBuf};

	/// (path, size, write time in ns), or None if there is no file
	///
	/// (путь, размер, время записи в нс) или None — файла нет
	pub type Sig = Option<(String, u64, u64)>;

	#[derive(Clone)]
	pub struct Entry {
		pub se: Sig,
		pub sr: Sig,
		pub pairs: Vec<Pair>,
		pub warn: Vec<String>,
		pub stat: Option<(usize, usize)>,
	}

	pub fn sig(p: &Option<PathBuf>) -> Sig {
		let p = p.as_ref()?;
		let m = std::fs::metadata(p).ok()?;
		let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos() as u64).unwrap_or(0);
		Some((p.to_string_lossy().into_owned(), m.len(), t))
	}

	const MAGIC: &[u8; 8] = b"KCCACHE2";

	/// Signature of the program itself: after a rebuild (another exe) the old cache is not valid, as the logic may have changed.
	///
	/// Подпись самой программы: после пересборки (другой exe) старый кэш не годится — могла измениться логика.
	fn exe_sig() -> (u64, u64) {
		std::env::current_exe().ok().and_then(|p| sig(&Some(p))).map(|s| (s.1, s.2)).unwrap_or((0, 0))
	}

	struct W(Vec<u8>);
	impl W {
		fn n(&mut self, v: u64) {
			self.0.extend_from_slice(&v.to_le_bytes());
		}
		fn s(&mut self, s: &str) {
			self.n(s.len() as u64);
			self.0.extend_from_slice(s.as_bytes());
		}
		fn sig(&mut self, s: &Sig) {
			match s {
				Some((p, a, b)) => {
					self.n(1);
					self.s(p);
					self.n(*a);
					self.n(*b);
				}
				None => self.n(0),
			}
		}
		fn side(&mut self, s: &Option<Side>) {
			match s {
				Some(x) => {
					self.n(1);
					self.s(&x.text);
					self.s(&x.path.to_string_lossy());
					self.n(x.line as u64);
					self.s(&x.name);
					self.s(&x.tag);
				}
				None => self.n(0),
			}
		}
	}

	struct R<'a>(&'a [u8], usize);
	impl R<'_> {
		fn n(&mut self) -> Option<u64> {
			let b = self.0.get(self.1..self.1 + 8)?;
			self.1 += 8;
			Some(u64::from_le_bytes(b.try_into().ok()?))
		}
		fn s(&mut self) -> Option<String> {
			let len = self.n()? as usize;
			let b = self.0.get(self.1..self.1.checked_add(len)?)?;
			self.1 += len;
			String::from_utf8(b.to_vec()).ok()
		}
		fn sig(&mut self) -> Option<Sig> {
			Some(if self.n()? == 1 { Some((self.s()?, self.n()?, self.n()?)) } else { None })
		}
		fn side(&mut self) -> Option<Option<Side>> {
			Some(if self.n()? == 1 { Some(Side { text: self.s()?, path: PathBuf::from(self.s()?), line: self.n()? as usize, name: self.s()?, tag: self.s()? }) } else { None })
		}
	}

	pub fn read(f: &Path) -> Option<HashMap<String, Entry>> {
		let d = std::fs::read(f).ok()?;
		if d.get(..8)? != MAGIC {
			return None;
		}
		let mut r = R(&d, 8);
		if (r.n()?, r.n()?) != exe_sig() {
			return None;
		}
		let mut m = HashMap::new();
		for _ in 0..r.n()? {
			let key = r.s()?;
			let (se, sr) = (r.sig()?, r.sig()?);
			let mut pairs = Vec::new();
			for _ in 0..r.n()? {
				let (file, id) = (r.s()?, r.s()?);
				let (en, ru) = (r.side()?, r.side()?);
				let service = r.n()? == 1;
				let who = u32::try_from(r.n()?).ok();
				let (skin, shown, func) = (r.s()?, r.s()?, r.s()?);
				let en_key = en.as_ref().map(|x| search_key(&x.text)).unwrap_or_default();
				let ru_key = ru.as_ref().map(|x| search_key(&x.text)).unwrap_or_default();
				pairs.push(Pair { file, id, en, ru, en_key, ru_key, service, who, skin, shown, func });
			}
			let mut warn = Vec::new();
			for _ in 0..r.n()? {
				warn.push(r.s()?);
			}
			let stat = if r.n()? == 1 { Some((r.n()? as usize, r.n()? as usize)) } else { None };
			m.insert(key, Entry { se, sr, pairs, warn, stat });
		}
		Some(m)
	}

	pub fn write(f: &Path, res: &[(String, Entry)]) {
		let mut w = W(MAGIC.to_vec());
		let (a, b) = exe_sig();
		w.n(a);
		w.n(b);
		w.n(res.len() as u64);
		for (key, e) in res {
			w.s(key);
			w.sig(&e.se);
			w.sig(&e.sr);
			w.n(e.pairs.len() as u64);
			for p in &e.pairs {
				w.s(&p.file);
				w.s(&p.id);
				w.side(&p.en);
				w.side(&p.ru);
				w.n(p.service as u64);
				w.n(p.who.map_or(u64::MAX, u64::from));
				w.s(&p.skin);
				w.s(&p.shown);
				w.s(&p.func);
			}
			w.n(e.warn.len() as u64);
			for x in &e.warn {
				w.s(x);
			}
			match e.stat {
				Some((x, y)) => {
					w.n(1);
					w.n(x as u64);
					w.n(y as u64);
				}
				None => w.n(0),
			}
		}
		if let Some(dir) = f.parent() {
			let _ = std::fs::create_dir_all(dir);
		}
		let tmp = f.with_extension("part");
		if std::fs::write(&tmp, &w.0).is_ok() && std::fs::rename(&tmp, f).is_err() {
			let _ = std::fs::remove_file(&tmp);
		}
	}
}

/// Are the original and translated files from different games? Some holds the warning text.
/// First by the folder (zero.exe / ao.exe, the game name in the folder name); if one folder's game is unknown, by the
/// content: in scenes present in both folders, a translation of the same game has the same script command on almost every line.
///
/// Английские и русские файлы из разных игр? Some — текст предупреждения.
/// Сначала по признакам папки (zero.exe / ao.exe, название игры в имени папки); если у одной из папок игра не определилась — по содержимому: в сценах,
/// которые есть в обеих папках, у перевода той же игры почти у каждой реплики та же команда скрипта.
fn game_mismatch(en_dir: &Path, ru_dir: &Path, data: &Data, scenes: &[(usize, usize)]) -> Option<String> {
	let empty = |d: &Path| std::fs::read_dir(d).map(|mut r| r.next().is_none()).unwrap_or(true);
	if empty(en_dir) || empty(ru_dir) {
		return None;
	}
	let by_dir = |d: &Path| -> Option<&'static str> {
		crate::crossbell::scena::detect_title(d).map(|t| t.label())
	};
	match (by_dir(en_dir), by_dir(ru_dir)) {
		(Some(a), Some(b)) if a != b => return Some(lformat!("Английские файлы — из {a}, русские — из {b}.", "English files are from {a}, Russian ones from {b}.")),
		(Some(_), Some(_)) => return None,
		_ => {}
	}
	let is_scene = |k: &str| k.starts_with("scena/");
	let (mut en_files, mut ru_files) = (0usize, 0usize);
	for (k, &(a, b)) in &data.files {
		if is_scene(k) {
			en_files += data.pairs[a..b].iter().any(|p| p.en.is_some()) as usize;
			ru_files += data.pairs[a..b].iter().any(|p| p.ru.is_some()) as usize;
		}
	}
	let common = scenes.len();
	let lines: usize = scenes.iter().map(|s| s.0).sum();
	let same: usize = scenes.iter().map(|s| s.1).sum();
	if common >= 3 && lines >= 100 && same * 2 < lines {
		return Some(lformat!("В {common} общих сценах совпали команды скрипта только у {}% реплик — так бывает, когда файлы из разных игр.", "In {common} common scenes, script commands match for only {}% of the lines: this happens when the files are from different games.", same * 100 / lines));
	}
	if common == 0 && en_files >= 20 && ru_files >= 20 {
		return Some(tr("Ни одной общей сцены в английских и русских файлах — так бывает, когда файлы из разных игр.", "The English and Russian files have no scene in common: this happens when the files are from different games.").into());
	}
	None
}


/// Whether `w` is in `hay` as a separate word (not part of another word).
///
/// Есть ли `w` в `hay` отдельным словом (не частью другого слова).
fn has_word(hay: &str, w: &str) -> bool {
	for (i, _) in hay.match_indices(w) {
		let before = hay[..i].chars().next_back();
		let after = hay[i + w.len()..].chars().next();
		let sep = |c: Option<char>| c.map(|c| !c.is_alphanumeric()).unwrap_or(true);
		if sep(before) && sep(after) {
			return true;
		}
	}
	false
}

/// A service name instead of text (TXT_SAVE_NIGHTMARE, chr0000_c15): changing it would break the script or the game.
///
/// Служебное имя вместо текста (TXT_SAVE_NIGHTMARE, chr0000_c15): его правка сломает скрипт или игру.
pub fn identifier(s: &str) -> bool {
	let t = s.trim();
	!t.is_empty() && t.contains('_') && t.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'-')
}

/// Match case in the search (the checkbox in the window).
///
/// «Учитывать регистр» в поиске (галочка в окне).
pub static CASE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Search: all words of the query must occur in the left OR the right text.
/// where_: 0 everywhere, 1 only the left, 2 only the right. whole: whole words only.
///
/// Поиск: все слова запроса должны встретиться в левом ИЛИ в правом тексте.
/// where_: 0 — везде, 1 — только левый, 2 — только правый. whole — только целые слова.
pub fn search(d: &Data, query: &str, where_: u8, whole: bool, limit: usize) -> (Vec<usize>, usize) {
	let words: Vec<String> = query.split_whitespace().map(search_key).filter(|w| !w.is_empty()).collect();
	if words.is_empty() {
		return (Vec::new(), 0);
	}
	let case = CASE.load(std::sync::atomic::Ordering::Relaxed);
	let exact: Vec<String> = query.split_whitespace().map(|w| fold(&clean(w, false)).replace('…', "...")).filter(|w| !w.is_empty()).collect();
	let mut out = Vec::new();
	let mut total = 0;
	for (i, p) in d.pairs.iter().enumerate() {
		let found = |hay: &str, ws: &[String]| ws.iter().all(|w| if whole { has_word(hay, w) } else { hay.contains(w.as_str()) });
		let side = |k: &str, s: &Option<Side>| found(k, &words) && (!case || s.as_ref().is_some_and(|s| found(&fold(&clean(&s.text, false)).replace('…', "..."), &exact)));
		let ok = match where_ {
			1 => side(&p.en_key, &p.en),
			2 => side(&p.ru_key, &p.ru),
			_ => side(&p.en_key, &p.en) || side(&p.ru_key, &p.ru),
		};
		if ok {
			total += 1;
			if out.len() < limit {
				out.push(i);
			}
		}
	}
	(out, total)
}

/// Dictionary entry: the English words (may be missing) and the Russian variant.
///
/// Запись словаря: английские слова (могут отсутствовать) и русский вариант.
#[derive(Clone, Debug)]
pub struct DictEntry {
	pub en: Vec<String>,
	pub ru: String,
}

fn is_cyr(s: &str) -> bool {
	s.chars().any(|c| ('а'..='я').contains(&c) || ('А'..='Я').contains(&c) || c == 'ё' || c == 'Ё')
}

/// Russian variants from a string (comma-separated); English words and long phrases are skipped.
///
/// Русские варианты из строки (через запятую); английские и длинные фразы пропускаются.
fn ru_terms(s: &str) -> Vec<String> {
	s.split([',', ';', '/', '|'])
		.flat_map(split_dash_variants)
		.map(|t| fold(&t.trim().to_lowercase()))
		.filter(|t| is_cyr(t) && t.chars().count() >= 2 && t.split_whitespace().count() <= 4)
		.collect()
}

/// Variants (grammatical cases) joined by dashes, like "Шизуна-Шизуне-Шизуны": each one is a separate Russian word.
/// Split only if every part is one Russian word.
///
/// «Шизуна-Шизуне-Шизуны» — варианты (падежи) через тире: каждый — отдельное русское слово.
/// Делится, только если все части — русские слова (одно слово в каждой части).
fn split_dash_variants(t: &str) -> Vec<String> {
	let parts: Vec<&str> = t.split(['-', '–', '—']).map(|x| x.trim()).collect();
	let lower: Vec<Vec<char>> = parts.iter().map(|x| x.to_lowercase().chars().collect()).collect();
	let same_stem = lower.iter().all(|w| w.len() >= 2 && lower[0].len() >= 2 && w[..2] == lower[0][..2]);
	if parts.len() > 1 && same_stem && parts.iter().all(|x| x.chars().count() >= 2 && is_cyr(x) && x.split_whitespace().count() == 1) {
		parts.iter().map(|x| x.to_string()).collect()
	} else {
		vec![t.to_string()]
	}
}

fn en_terms(s: &str) -> Vec<String> {
	s.split([',', ';', '/', '|'])
		.map(|t| { let t = fold(&t.trim().to_lowercase()); t.strip_suffix("'s").or_else(|| t.strip_suffix("’s")).or_else(|| t.strip_suffix("\"s")).map(|x| x.to_string()).unwrap_or(t) })
		.filter(|t| !t.is_empty() && !is_cyr(t) && t.chars().any(|c| c.is_ascii_alphabetic()))
		.collect()
}

/// Japanese words of the original: "ヴァン", "ロイド・バニングス (Roido baningusu)"; the reading in brackets is not part of the word.
///
/// Японские слова оригинала: «ヴァン», «ロイド・バニングス (Roido baningusu)» — чтение в скобках не часть слова.
fn jp_terms(s: &str) -> Vec<String> {
	s.split([',', ';', '/', '|', '\n', '、'])
		.map(|t| fold(&t.split(['(', '（', '[']).next().unwrap_or("").trim().to_lowercase()))
		.filter(|t| is_jp(t))
		.collect()
}

/// Japanese word in a text. Words aren't separated by spaces, so it is searched inside the line, but a katakana word
/// can't be a piece of a longer katakana word: "ベル" is not in "クロスベル" (while "ヴァン" is in "ヴァン・アークライド").
///
/// Японское слово в тексте. Слова не разделены пробелами, поэтому ищется внутри строки, но слово катаканой не
/// может быть куском более длинного слова катаканой: «ベル» нет в «クロスベル» (а «ヴァン» в «ヴァン・アークライド» есть).
fn has_jp_at(text: &[char], w: &[char]) -> bool {
	let kata = |c: Option<&char>| c.is_some_and(|&c| matches!(c, '\u{30a1}'..='\u{30fa}' | 'ー'));
	if w.is_empty() || w.len() > text.len() {
		return false;
	}
	(0..=text.len() - w.len()).any(|i| {
		text[i..i + w.len()] == *w
			&& !(kata(w.first()) && i > 0 && kata(text.get(i - 1)))
			&& !(kata(w.last()) && kata(text.get(i + w.len())))
	})
}

/// Has Japanese characters (kana, kanji).
///
/// Есть японские знаки (кана, иероглифы).
fn is_jp(s: &str) -> bool {
	s.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'))
}

fn push(out: &mut Vec<DictEntry>, en: &[String], ru: &str) {
	let mut terms = ru_terms(ru);
	for t in ru.split([',', ';', '/', '|']).map(|t| fold(&t.trim().to_lowercase())) {
		if !is_cyr(&t) && t.chars().count() >= 2 && en.contains(&t) && !terms.contains(&t) {
			terms.push(t);
		}
	}
	for r in terms {
		if let Some(e) = out.iter_mut().find(|e| e.ru == r) {
			for x in en {
				if !e.en.contains(x) {
					e.en.push(x.clone());
				}
			}
		} else {
			out.push(DictEntry { en: en.to_vec(), ru: r });
		}
	}
}

/// Dictionary. Any JSON shape ({"Bracer": "брейсер"}, [{"en": "Bracer", "ru": "брейсер"}] …)
/// or text with one entry per line: "Bracer = брейсер", "брецер", "# comment".
///
/// Словарь. Формат — JSON любой формы ({"Bracer": "брейсер"}, [{"en": "Bracer", "ru": "брейсер"}] …)
/// или текст по строке на запись: «Bracer = брейсер», «брецер», «# комментарий».
pub fn load_dict(path: &Path) -> Result<Vec<DictEntry>, String> {
	let src = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
	let text = String::from_utf8(src.clone()).unwrap_or_else(|_| src.iter().map(|&b| cp1251(b)).collect());
	let body = text.trim_start_matches('\u{feff}').trim_start();
	let mut out: Vec<DictEntry> = Vec::new();
	if body.starts_with('{') || body.starts_with('[') {
		let clean_body = strip_json_comments(body);
		let v: serde_json::Value = serde_json::from_str(&clean_body).map_err(|e| lformat!("ошибка в JSON словаря: {e}", "error in the dictionary JSON: {e}"))?;
		fn walk(v: &serde_json::Value, en: &[String], out: &mut Vec<DictEntry>) {
			match v {
				serde_json::Value::String(s) => push(out, en, s),
				serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, en, out)),
				serde_json::Value::Object(o) => {
					let mut sib: Vec<String> = en.to_vec();
					for (k, x) in o {
						let en_field = ["en", "eng", "english", "source", "original", "term", "word"].contains(&k.to_lowercase().as_str());
						if let (true, serde_json::Value::String(s)) = (en_field, x) {
							sib.extend(en_terms(s));
						}
						if let (true, serde_json::Value::String(s)) = (["jp", "ja", "jpn", "japanese", "японский"].contains(&k.to_lowercase().as_str()), x) {
							sib.extend(jp_terms(s));
						}
					}
					for (k, x) in o {
						let kl = k.to_lowercase();
						let lang = ["jp", "ja", "jpn", "japanese", "японский", "fr", "de", "es", "it", "pt", "ko", "zh", "cn", "tw", "sc", "tc"].contains(&kl.as_str());
						if lang || kl.starts_with('_') || kl.starts_with('#') || ["comment", "comments", "note", "notes", "коммент", "комментарий", "примечание"].contains(&kl.as_str()) {
							continue;
						}
						let mut e = sib.clone();
						let ke = en_terms(k);
						let field = ["en", "ru", "eng", "rus", "english", "russian", "source", "target", "original", "translation", "term", "word", "note", "comment", "id", "key", "value", "cases"]
							.contains(&k.to_lowercase().as_str());
						if !field {
							e.extend(ke);
						}
						if is_cyr(k) && !x.is_array() && !x.is_object() {
							push(out, &e, k);
						}
						if x.is_string() && ["en", "eng", "english", "source", "original", "term", "word"].contains(&kl.as_str()) {
							continue;
						}
						walk(x, &e, out);
					}
				}
				_ => {}
			}
		}
		walk(&v, &[], &mut out);
	} else {
		for l in body.lines() {
			let l = l.trim();
			if l.is_empty() || l.starts_with('#') || l.starts_with(';') || l.starts_with("//") {
				continue;
			}
			match l.split_once('=').or_else(|| l.split_once(':')).or_else(|| l.split_once('\t')).or_else(|| l.split_once('→')).or_else(|| l.split_once(" - ")) {
				Some((a, b)) => {
					let (en, ru) = if is_cyr(a) && !is_cyr(b) { (b, a) } else { (a, b) };
					push(&mut out, &en_terms(en), ru);
				}
				None => {
					if l.split_whitespace().count() <= 2 && !l.contains('(') {
						push(&mut out, &[], l)
					}
				}
			}
		}
	}
	Ok(out)
}

/// Dictionary from the sheets of a translation glossary (.xlsx from the .dat dictionary).
/// The header row is the first one with an English column; Russian is the Russian or final-variant column. If there is a
/// column with a final ✓ mark, only ticked rows are taken. Sheets marked for removal or temporary, and sheets without such
/// a header, are skipped.
///
/// Словарь из вкладок справочника переводов (.xlsx из словаря .dat).
/// Строка заголовков — первая, где есть «Английский»; английский — этот столбец, русский — «Русский…»
/// или «Итоговый вариант». Если есть столбец «Финальный вариант ✓» — берутся только строки с галочкой.
/// Вкладки «(На удаление)», «(Временно)…» и вкладки без такого заголовка пропускаются.
pub fn dict_from_books<'a>(books: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Result<Vec<DictEntry>, String> {
	use calamine::{Data, Reader, Xlsx};
	fn text(d: &Data) -> String {
		match d {
			Data::String(s) => s.trim().to_string(),
			Data::Bool(b) => if *b { "TRUE".into() } else { String::new() },
			Data::Empty => String::new(),
			x => x.to_string(),
		}
	}
	let mut out: Vec<DictEntry> = Vec::new();
	let mut used = 0;
	for (name, data) in books {
		let stem = name.rsplit('/').next().unwrap_or(name);
		if !stem.to_lowercase().ends_with(".xlsx") || stem.starts_with('(') {
			continue;
		}
		let mut wb: Xlsx<_> = calamine::open_workbook_from_rs(std::io::Cursor::new(data)).map_err(|e| format!("{stem}: {e}"))?;
		let Some(Ok(range)) = wb.worksheet_range_at(0) else { continue };
		let rows: Vec<Vec<String>> = range.rows().map(|r| r.iter().map(text).collect()).collect();
		let Some(h) = rows.iter().take(10).position(|r| r.iter().any(|c| c.contains("Английский") || c.contains("English"))) else { continue };
		let find = |f: &dyn Fn(&str) -> bool| rows[h].iter().position(|c| f(c));
		let (Some(en), Some(ru)) = (find(&|c| c.contains("Английский") || c.contains("English")), find(&|c| c.starts_with("Русский") || c.starts_with("Итоговый вариант") || c.starts_with("Russian"))) else { continue };
		let fin = find(&|c| c.contains("Финальный") || c.contains("Final"));
		let jp = find(&|c| c.contains("Японск"));
		used += 1;
		for r in &rows[h + 1..] {
			let get = |i: usize| r.get(i).map(|s| s.as_str()).unwrap_or("");
			if let Some(f) = fin
				&& !matches!(get(f), "TRUE" | "☑" | "✓") {
					continue;
				}
			let (e, t) = (get(en), get(ru));
			if t.is_empty() || t.contains("??") {
				continue;
			}
			let e = e.split('[').next().unwrap_or("").replace('\n', ",");
			let mut src = en_terms(&e);
			if let Some(j) = jp {
				src.extend(jp_terms(get(j)));
			}
			push(&mut out, &src, &t.replace('\n', ","));
		}
	}
	if used == 0 {
		return Err(tr("в словаре нет ни одной вкладки с заголовками «Английский» и «Русский»", "the dictionary has no tab with 'English' and 'Russian' headers").into());
	}
	Ok(out)
}

/// Separate words of an entry: "Laura S. Arseid" -> laura, arseid; "Leonhardt (Loewe)" -> leonhardt, loewe.
///
/// Отдельные слова записи: «Laura S. Arseid» -> laura, arseid; «Leonhardt (Loewe)» -> leonhardt, loewe.
fn name_words(phrase: &str) -> Vec<String> {
	phrase
		.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '\''))
		.map(|w| w.trim_matches(|c| c == '-' || c == '\''))
		.filter(|w| w.chars().count() >= 2)
		.map(|w| w.to_string())
		.collect()
}

/// What to highlight for a search query: only dictionary words, and only in the column of the query's language:
/// (English words, Russian words). Each word of the query is highlighted separately: "Van" only Van, "Arkride" only
/// Arkride, "Van Arkride" both. A Russian query may have an ending: "Вана" finds "Ван" in the dictionary.
///
/// Что подсвечивать по запросу поиска — только слова из словаря и только в столбце того языка,
/// на котором написан запрос: (английские слова, русские слова).
/// Каждое слово запроса подсвечивается отдельно: «Van» — только Van, «Arkride» — только Arkride,
/// «Van Arkride» — оба. По-русски запрос может быть с окончанием: «Вана» найдёт в словаре «Ван».
pub fn terms_for_query(dict: &[DictEntry], query: &str) -> (Vec<String>, Vec<String>) {
	let q = fold(&query.trim().to_lowercase());
	let mut en: Vec<String> = Vec::new();
	let mut ru: Vec<String> = Vec::new();
	for w in name_words(&q) {
		if is_cyr(&w) {
			for e in dict {
				for p in name_words(&e.ru) {
					let hit = p == w || (w.starts_with(p.as_str()) && p.chars().count() >= 3);
					if hit && !ru.contains(&p) {
						ru.push(p);
					}
				}
			}
		} else {
			for e in dict {
				for x in &e.en {
					for p in name_words(x) {
						if p == w && !en.contains(&p) {
							en.push(p);
						}
					}
				}
				if !is_cyr(&e.ru) {
					for p in name_words(&e.ru) {
						if p == w && !ru.contains(&p) {
							ru.push(p);
						}
					}
				}
			}
		}
	}
	en.sort_by_key(|t| std::cmp::Reverse(t.chars().count()));
	ru.sort_by_key(|t| std::cmp::Reverse(t.chars().count()));
	(en, ru)
}

/// Dictionary highlight in both columns: the query word and its dictionary pair. Searching "bracer" highlights
/// Bracer in English and "брейсер" in Russian; searching "брейсер" does the opposite.
///
/// Словарная подсветка в обоих столбцах: слово запроса и его пара из словаря —
/// ищете «bracer» → Bracer в английском и «брейсер» в русском; ищете «брейсер» → наоборот.
pub fn pair_terms_for_query(dict: &[DictEntry], query: &str) -> (Vec<String>, Vec<String>) {
	let (mut en, mut ru) = terms_for_query(dict, query);
	let q = fold(&query.trim().to_lowercase());
	for w in name_words(&q) {
		if is_cyr(&w) {
			for e in dict {
				let hit = name_words(&e.ru).iter().any(|p| *p == w || (w.starts_with(p.as_str()) && p.chars().count() >= 3));
				if hit {
					for x in &e.en {
						for p in name_words(x) {
							if !en.contains(&p) {
								en.push(p);
							}
						}
					}
				}
			}
		}
	}
	for r in ru_words_for_query(dict, query) {
		if !is_cyr(&r) || ru.contains(&r) {
			continue;
		}
		ru.push(r);
	}
	en.sort_by_key(|t| std::cmp::Reverse(t.chars().count()));
	ru.sort_by_key(|t| std::cmp::Reverse(t.chars().count()));
	(en, ru)
}

/// Russian words to count for a query: for an English word its dictionary translation (for "Van Arkride" the word
/// in the same position), for a Russian one the query word itself.
///
/// Русские слова для подсчёта по запросу: английское слово — его перевод из словаря
/// (для «Van Arkride» — слово на той же позиции), русское — само слово из запроса.
pub fn ru_words_for_query(dict: &[DictEntry], query: &str) -> Vec<String> {
	let q = fold(&query.trim().to_lowercase());
	let mut out: Vec<String> = Vec::new();
	for w in name_words(&q) {
		if is_cyr(&w) {
			if !out.contains(&w) {
				out.push(w);
			}
			continue;
		}
		for e in dict {
			let ru_w = name_words(&e.ru);
			for x in &e.en {
				let en_w = name_words(x);
				if let Some(pos) = en_w.iter().position(|p| *p == w) {
					let pick: Vec<String> = if en_w.len() == ru_w.len() { vec![ru_w[pos].clone()] } else { ru_w.clone() };
					for r in pick {
						if !out.contains(&r) {
							out.push(r);
						}
					}
				}
			}
		}
	}
	out
}

/// How many times a word occurs in the Russian text of the found rows (and in how many rows).
/// Counted inside words with endings too: "брейсер" in "брейсерами".
///
/// Сколько раз слово встречается в русском тексте найденных строк (и в скольких строках).
/// Считается и внутри слова с окончанием: «брейсер» в «брейсерами».
pub fn count_ru(d: &Data, rows: &[usize], word: &str) -> (usize, usize) {
	count_ru_any(d, rows, &[word.to_string()])
}

/// The same for several variants at once ("шизуна", "шизуны", "шизуне"): a row is counted once.
///
/// То же для нескольких вариантов сразу («шизуна», «шизуны», «шизуне»): строка считается один раз.
pub fn count_ru_any(d: &Data, rows: &[usize], words: &[String]) -> (usize, usize) {
	let (mut times, mut lines) = (0, 0);
	for &i in rows {
		if let Some(r) = &d.pairs[i].ru {
			let n = highlights(&clean(&r.text, false), words).len();
			if n > 0 {
				times += n;
				lines += 1;
			}
		}
	}
	(times, lines)
}

/// Whether the word is in the text (from a word start; with `whole`, the whole word, allowing an "'s" ending).
///
/// Есть ли слово в тексте (с начала слова; целиком — если `whole`, допускается окончание «'s»).
fn has_word_at(text: &[char], w: &[char], whole: bool) -> bool {
	if w.is_empty() || w.len() > text.len() {
		return false;
	}
	for i in 0..=text.len() - w.len() {
		if (i == 0 || !text[i - 1].is_alphanumeric()) && text[i..i + w.len()] == *w {
			if !whole {
				return true;
			}
			let next = text.get(i + w.len());
			let after = text.get(i + w.len() + 1);
			if next.map(|c| !c.is_alphanumeric()).unwrap_or(true) || (matches!(next, Some('\'') | Some('"')) && after == Some(&'s')) || next == Some(&'s') && after.map(|c| !c.is_alphanumeric()).unwrap_or(true) {
				return true;
			}
		}
	}
	false
}

fn fold_chars(s: &str) -> Vec<char> {
	fold(&clean(s, false).to_lowercase()).chars().collect()
}

/// "As in the dictionary" state of a row: 0 no dictionary words in the English text, 1 every dictionary word found in
/// the English text has its dictionary translation in the Russian one, 2 somewhere the translation differs.
/// Whole words: Russian dictionary words match only whole (with no endings); the case forms are listed in the dictionary itself.
///
/// Строка «как в словаре»: 0 — слов из словаря в английском нет, 1 — для каждого слова словаря,
/// которое есть в английском, в русском стоит перевод из словаря, 2 — где-то перевод другой.
/// «Слово целиком»: русские слова словаря совпадают только целиком (без любых окончаний) —
/// падежные формы перечисляются в словаре сами («Шизуна-Шизуне-Шизуны»).
pub static EXACT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn exact() -> bool {
	EXACT.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn dict_status(en: &str, ru: &str, dict: &[DictEntry]) -> u8 {
	if dict.is_empty() {
		return 0;
	}
	let (any, failed) = DictIndex::new(dict).check(en, ru);
	if !failed.is_empty() { 2 } else if any { 1 } else { 0 }
}

/// Dictionary prepared for checking rows: English term -> all allowed Russian variants from all dictionary entries
/// (several entries with one name: any of them is enough). For speed, terms are grouped by their first word: a row is
/// checked only against terms whose first word it contains.
///
/// Словарь, подготовленный для проверки строк: английский термин -> все допустимые русские варианты из всех
/// записей словаря («Шизуна-Шизуне-Шизуны», несколько записей с одним именем — достаточно любого из них).
/// Для скорости термины разложены по первому слову: строку сверяют только с терминами, чьё первое слово в ней есть.
pub struct DictIndex {
	terms: Vec<(String, Vec<String>)>,
	pos: HashMap<String, usize>,
	by_first: HashMap<String, Vec<usize>>,
	/// terms that don't start with a letter or digit are always checked
	///
	/// термины, которые начинаются не с буквы или цифры, — проверяются всегда
	always: Vec<usize>,
	/// Japanese terms by their first character (Japanese has no spaces, so they are searched inside the line)
	///
	/// японские термины по первому знаку (в японском нет пробелов — ищутся внутри строки)
	jp: HashMap<char, Vec<usize>>,
}

impl DictIndex {
	pub fn new(dict: &[DictEntry]) -> DictIndex {
		let mut terms: Vec<(String, Vec<String>)> = Vec::new();
		let mut pos: HashMap<String, usize> = HashMap::new();
		for d in dict {
			for x in &d.en {
				match pos.get(x.as_str()) {
					Some(&k) => {
						let v = &mut terms[k].1;
						if !v.contains(&d.ru) {
							v.push(d.ru.clone())
						}
					}
					None => {
						pos.insert(x.clone(), terms.len());
						terms.push((x.clone(), vec![d.ru.clone()]));
					}
				}
			}
		}
		let mut by_first: HashMap<String, Vec<usize>> = HashMap::new();
		let mut always = Vec::new();
		let mut jp: HashMap<char, Vec<usize>> = HashMap::new();
		for (k, (t, _)) in terms.iter().enumerate() {
			if is_jp(t) {
				if let Some(c) = t.chars().next() {
					jp.entry(c).or_default().push(k);
				}
				continue;
			}
			let first = t.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
			if first.is_empty() {
				always.push(k);
			} else {
				by_first.entry(first.to_string()).or_default().push(k);
			}
		}
		DictIndex { terms, pos, by_first, always, jp }
	}

	/// (whether the English text has dictionary terms; terms with none of their variants in the Russian text, with the variants).
	///
	/// (есть ли в английском термины словаря; термины, для которых в русском нет ни одного варианта, — с вариантами).
	pub fn check(&self, en: &str, ru: &str) -> (bool, Vec<(String, Vec<String>)>) {
		let e = fold_chars(en);
		let r = fold_chars(ru);
		let has_ru = |v: &str| has_word_at(&r, &v.chars().collect::<Vec<_>>(), exact());
		let single = |w: &str| -> Vec<String> { self.pos.get(w).map(|&k| self.terms[k].1.clone()).unwrap_or_default() };
		let text: String = e.iter().collect();
		let mut cand: Vec<usize> = self.always.clone();
		for w in text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
			for key in [Some(w), w.strip_suffix('s')].into_iter().flatten() {
				if let Some(v) = self.by_first.get(key) {
					cand.extend(v);
				}
			}
		}
		if is_jp(&text) {
			for c in text.chars() {
				if let Some(v) = self.jp.get(&c) {
					cand.extend(v);
				}
			}
		}
		cand.sort_unstable();
		cand.dedup();
		let mut any = false;
		let mut failed = Vec::new();
		for k in cand {
			let (t, variants) = &self.terms[k];
			let here = if is_jp(t) { has_jp_at(&e, &t.chars().collect::<Vec<_>>()) } else { has_word_at(&e, &t.chars().collect::<Vec<_>>(), true) };
			if !here {
				continue;
			}
			any = true;
			if variants.iter().any(|v| has_ru(v)) {
				continue;
			}
			let tw = name_words(t);
			if tw.len() > 1 {
				let ok = tw.iter().enumerate().all(|(pos, w)| {
					let mut v: Vec<String> = variants.iter().filter_map(|x| {
						let xw = name_words(x);
						(xw.len() == tw.len()).then(|| xw[pos].clone())
					}).collect();
					v.extend(single(w));
					!v.is_empty() && v.iter().any(|x| has_ru(x))
				});
				if ok {
					continue;
				}
			}
			failed.push((t.clone(), variants.clone()));
		}
		(any, failed)
	}
}

/// Removes // … and # … comments at the line start or after a value (outside quotes), and /* … */.
///
/// Убирает комментарии // … и # … в начале строки или после значения (вне кавычек), а также /* … */.
fn strip_json_comments(src: &str) -> String {
	let mut out = String::with_capacity(src.len());
	let mut in_str = false;
	let mut esc = false;
	let mut chars = src.chars().peekable();
	let mut line_start = true;
	while let Some(c) = chars.next() {
		if in_str {
			out.push(c);
			if esc {
				esc = false;
			} else if c == '\\' {
				esc = true;
			} else if c == '"' {
				in_str = false;
			}
			continue;
		}
		let comment_line = (c == '/' && chars.peek() == Some(&'/')) || (c == '#' && line_start);
		if comment_line {
			while let Some(&n) = chars.peek() {
				if n == '\n' {
					break;
				}
				chars.next();
			}
			continue;
		}
		if c == '/' && chars.peek() == Some(&'*') {
			chars.next();
			let mut prev = ' ';
			for n in chars.by_ref() {
				if prev == '*' && n == '/' {
					break;
				}
				prev = n;
			}
			continue;
		}
		if c == '"' {
			in_str = true;
		}
		if c == '\n' {
			line_start = true;
		} else if !c.is_whitespace() {
			line_start = false;
		}
		out.push(c);
	}
	let mut res = String::with_capacity(out.len());
	let v: Vec<char> = out.chars().collect();
	let mut in_s = false;
	let mut e = false;
	for (i, &c) in v.iter().enumerate() {
		if in_s {
			if e { e = false } else if c == '\\' { e = true } else if c == '"' { in_s = false }
			res.push(c);
			continue;
		}
		if c == '"' {
			in_s = true;
		}
		if c == ',' {
			let next = v[i + 1..].iter().find(|x| !x.is_whitespace());
			if matches!(next, Some('}') | Some(']')) {
				continue;
			}
		}
		res.push(c);
	}
	res
}

fn cp1251(b: u8) -> char {
	match b {
		0..=0x7f => b as char,
		0xc0..=0xff => char::from_u32(0x410 + (b as u32 - 0xc0)).unwrap_or('?'),
		0xa8 => 'Ё',
		0xb8 => 'ё',
		_ => '?',
	}
}

/// Where dictionary words are in the text: ranges in CHARACTERS (indices in text.chars()), not bytes.
///
/// Где в тексте словарные слова: диапазоны в СИМВОЛАХ (номера в text.chars()), не в байтах.
pub fn highlights(text: &str, dict: &[String]) -> Vec<(usize, usize)> {
	if dict.is_empty() {
		return Vec::new();
	}
	let low: Vec<char> = text.chars().map(|c| fold(&c.to_lowercase().next().unwrap_or(c).to_string()).chars().next().unwrap_or(c)).collect();
	let mut marks = vec![false; low.len()];
	for t in dict {
		let tc: Vec<char> = t.chars().collect();
		if tc.len() > low.len() {
			continue;
		}
		for i in 0..=low.len() - tc.len() {
			let starts_word = i == 0 || !low[i - 1].is_alphanumeric();
			let ends_ok = || {
				if !exact() {
					return true;
				}
				let next = low.get(i + tc.len());
				let after = low.get(i + tc.len() + 1);
				next.map(|c| !c.is_alphanumeric()).unwrap_or(true) || (matches!(next, Some('\'') | Some('"')) && after == Some(&'s'))
			};
			if starts_word && low[i..i + tc.len()] == tc[..] && ends_ok() {
				for m in &mut marks[i..i + tc.len()] {
					*m = true;
				}
			}
		}
	}
	let mut out = Vec::new();
	let mut i = 0;
	while i < marks.len() {
		if marks[i] {
			let s = i;
			while i < marks.len() && marks[i] {
				i += 1;
			}
			out.push((s, i));
		} else {
			i += 1;
		}
	}
	out
}
