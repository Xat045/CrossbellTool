//! Batch processing of folders: decompiling and building.
//!
//! Пакетная обработка папок: декомпиляция и сборка.

#[allow(unused_imports)]
use crate::{leprintln, lformat, lprintln};
#[allow(unused_imports)]
use crate::lang::tr;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::crossbell::scena::Title;
use crate::crossbell::{dt, itp, scena, scena_json};

pub const MANIFEST: &str = ".kiseki_manifest.tsv";
pub const MOD_DIR: &str = "Translation patch files";
pub const ORIG_DIR: &str = "_original";

#[derive(Clone, Debug)]
pub struct Options {
	pub title: Title,
	/// folder with the game files (for decompiling)
	///
	/// папка с файлами игры (для декомпиляции)
	pub game_dir: PathBuf,
	/// folder with the texts / PNG
	///
	/// папка с текстами/PNG
	pub proj_dir: PathBuf,
	/// where to put the built files
	///
	/// куда класть собранные файлы
	pub out_dir: PathBuf,
	pub scena: bool,
	pub tables: bool,
	pub textures: bool,
	/// decompile: the other data files go into the project as they are (they get into the build only if you changed them)
	///
	/// декомпиляция: остальные файлы data — в проект как есть (в сборку попадают, только если вы их изменили)
	pub other: bool,
	/// decompile: a file that can't be decompiled goes into the project as it is (otherwise it is skipped with a log entry)
	///
	/// декомпиляция: файл, который не разобрался, — в проект как есть (иначе пропустить, только запись в журнале)
	pub keep_failed: bool,
	/// decompile: textures to .dds (the same BC7 blocks, no re-encoding) instead of .png
	///
	/// декомпиляция: текстуры в .dds (те же блоки BC7, без перекодирования), а не в .png
	pub tex_dds: bool,
	pub tables_json: bool,
	/// build: first check the translation of the changed scenes and tables (service codes, placeholders); if broken, don't build
	///
	/// сборка: сначала проверить перевод изменённых сцен и таблиц (служебные коды, подстановки) — сломано: не собирать
	pub check: bool,
	/// file name mask: "c01*, t_town" (empty = all)
	///
	/// маска имён файлов: "c01*, t_town" (пусто = все)
	pub mask: String,
	/// build: only files changed since decompiling
	///
	/// сборка: только изменённые после декомпиляции файлы
	pub only_changed: bool,
	/// decompile: overwrite texts you have already changed
	///
	/// декомпиляция: перезаписывать тексты, уже изменённые вами
	pub overwrite_edited: bool,
	/// decompile: only these data folders (lowercase: "scena_us", "visual"…); None: all folders
	///
	/// декомпиляция: только эти папки data (нижний регистр: «scena_us», «visual»…); None — все папки
	pub include: Option<Vec<String>>,
	/// build: only these project folders (lowercase); None: all
	///
	/// сборка: только эти папки проекта (нижний регистр); None — все
	pub build_only: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
	Scena,
	Table,
	Texture,
	Other,
	Sprite,
}

/// Mark in the manifest: the file is in the project as it is in the game.
///
/// Метка в манифесте: файл лежит в проекте как есть, в том виде, как в игре.
const RAW: &str = "raw";

impl Kind {
	fn label(self) -> &'static str {
		match self {
			Kind::Scena => tr("диалоги", "dialogues"),
			Kind::Table => tr("таблицы", "tables"),
			Kind::Texture => tr("текстуры", "textures"),
			Kind::Other => tr("прочие файлы (как есть)", "other files (as they are)"),
			Kind::Sprite => tr("спрайты .itc", ".itc sprites"),
		}
	}
}

/// Game mark in the project folder: another game can't be decompiled into it or built from it.
///
/// Отметка игры в папке проекта: разобрать туда другую игру или собрать её как другую нельзя.
const GAME_MARK: &str = ".kiseki_game.txt";

/// Game the project was decompiled for.
///
/// Игра, для которой разобран проект.
pub fn project_game(proj: &Path) -> Option<Title> {
	let s = std::fs::read_to_string(proj.join(GAME_MARK)).ok()?;
	[Title::Zero, Title::Azure].into_iter().find(|t| t.key() == s.trim())
}

/// The project folder is used by another game; they must not be mixed.
///
/// Папка проекта занята другой игрой — нельзя смешивать.
fn project_mismatch(o: &Options) -> Option<String> {
	let pg = project_game(&o.proj_dir).filter(|&pg| pg != o.title)?;
	Some(lformat!("Папка проекта {} — для игры {}, а сейчас выбрана {}. Укажите для этой игры другую папку проекта.", "The project folder {} is for {}, but {} is selected now. Choose another project folder for this game.", o.proj_dir.display(), pg.label(), o.title.label()))
}

/// How many times a project file is larger than the game file (measured on Trails from Zero).
///
/// Во сколько раз файл проекта больше файла игры (замерено на Trails from Zero).
fn unpack_factor(k: Kind) -> f64 {
	match k {
		Kind::Scena => 4.3,
		Kind::Table => 1.3,
		Kind::Texture | Kind::Sprite => 1.5,
		Kind::Other => 1.0,
	}
}

pub trait Sink: Sync {
	fn log(&self, s: &str);
	fn progress(&self, done: usize, total: usize);
	fn cancelled(&self) -> bool { false }
	/// which file is being processed (for the window's status line: the name and how many are left)
	///
	/// какой файл сейчас в работе (для строки состояния окна: имя и сколько осталось)
	fn current(&self, _name: &str) {}
	/// how long a file took (for LOG\LOG.txt next to the program)
	///
	/// сколько шёл файл (для LOG\LOG.txt рядом с программой)
	fn file_time(&self, _name: &str, _d: std::time::Duration) {}
	fn kind_done(&self, _kind: &str) {}
	fn plan(&self, _key: &str, _shown: &str, _files: usize) {}
	fn part_done(&self, _key: &str) {}
}

#[derive(Default, Debug)]
pub struct Summary {
	pub ok: usize,
	pub skipped: usize,
	pub failed: usize,
	pub warnings: usize,
	/// the build was stopped by the translation check: what is broken
	///
	/// сборка остановлена проверкой перевода: что сломано
	pub check: Vec<String>,
}

fn fnv(data: &[u8]) -> u64 {
	let mut h: u64 = 0xcbf29ce484222325;
	for &b in data {
		h ^= b as u64;
		h = h.wrapping_mul(0x100000001b3);
	}
	h
}

fn wildcard(pat: &[char], s: &[char]) -> bool {
	match (pat.first(), s.first()) {
		(None, None) => true,
		(Some('*'), _) => wildcard(&pat[1..], s) || (!s.is_empty() && wildcard(pat, &s[1..])),
		(Some('?'), Some(_)) => wildcard(&pat[1..], &s[1..]),
		(Some(a), Some(b)) if a == b => wildcard(&pat[1..], &s[1..]),
		_ => false,
	}
}

/// Whether a file name (without extension) matches the mask.
///
/// Совпадает ли имя файла (без расширения) с маской.
pub fn mask_match(mask: &str, stem: &str) -> bool {
	let pats: Vec<&str> = mask.split(|c: char| c == ',' || c == ';' || c.is_whitespace()).filter(|p| !p.is_empty()).collect();
	if pats.is_empty() {
		return true;
	}
	let s: Vec<char> = stem.to_lowercase().chars().collect();
	pats.iter().any(|p| {
		let p = p.to_lowercase();
		let full: Vec<char> = p.chars().collect();
		let base = p.split('.').next().unwrap_or(&p).to_string();
		let bc: Vec<char> = base.chars().collect();
		wildcard(&full, &s) || (p.contains('.') && bc.iter().any(|&c| c != '*' && c != '?') && wildcard(&bc, &s))
	})
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
	let Ok(rd) = std::fs::read_dir(dir) else { return };
	let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
	entries.sort();
	for p in entries {
		if p.is_dir() {
			let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
			if n.starts_with("_backup") || n == MOD_DIR || n == ORIG_DIR { continue }
			walk(&p, out);
		} else {
			out.push(p);
		}
	}
}

fn file_name(p: &Path) -> String {
	p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Monster file battle/dat/msNNNNN.dat (lowercase name): decompiled as a table (crafts, name, description).
///
/// Файл монстра battle/dat/msNNNNN.dat (имя в нижнем регистре): разбирается как таблица (приёмы, имя, описание).
fn is_monster(lname: &str) -> bool {
	lname.len() == 11 && lname.starts_with("ms") && lname.ends_with(".dat") && lname[2..7].bytes().all(|c| c.is_ascii_digit())
}

/// Name without extension ("t_town._dt" -> "t_town", "c0100.bin" -> "c0100").
///
/// Имя без расширения («t_town._dt» -> «t_town», «c0100.bin» -> «c0100»).
fn stem_of(name: &str) -> String {
	name.split('.').next().unwrap_or(name).to_string()
}

fn is_in_scena_dir(rel: &Path, base: &Path) -> bool {
	let base_is = base.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with("scena")).unwrap_or(false);
	base_is || rel.parent().map(|p| p.components().any(|c| c.as_os_str().to_string_lossy().to_lowercase().starts_with("scena"))).unwrap_or(false)
}

/// Path of a file relative to the game's data folder: "scena_us/c0100.bin", "visual_us/c_plac00.itp".
/// This way the folder structure in the project and in the output always repeats the game's data folder.
///
/// Путь файла относительно папки data игры: «scena_us/c0100.bin», «visual_us/c_plac00.itp».
/// Так структура папок в проекте и в результате всегда повторяет data игры.
fn data_rel(f: &Path, game_dir: &Path) -> PathBuf {
	let rel = f.strip_prefix(game_dir).unwrap_or(f).to_path_buf();
	let comps: Vec<_> = rel.components().collect();
	if comps.len() >= 2
		&& let Some(pos) = comps[..comps.len() - 1].iter().rposition(|c| c.as_os_str().to_string_lossy().eq_ignore_ascii_case("data")) {
			return comps[pos + 1..].iter().collect();
		}
	if rel.parent().map(|p| p.as_os_str().is_empty()).unwrap_or(true)
		&& let Some(n) = game_dir.file_name() {
			return Path::new(n).join(rel);
		}
	if let Some(pos) = comps[..comps.len().saturating_sub(1)].iter().position(|c| section_of(&c.as_os_str().to_string_lossy()) < SECTIONS.len() - 1)
		&& pos > 0 {
			return comps[pos..].iter().collect();
		}
	rel
}

/// Original game file for a file being built ("text_us/t_item._dt"): the source folder may be the game root, the data
/// folder or the text_us folder itself. None if not found (built without comparing with the original).
///
/// Исходный файл игры для собираемого («text_us/t_item._dt»): папка «Откуда» может быть корнем игры,
/// папкой data или самой папкой text_us. None — не нашёлся (собираем без сверки с оригиналом).
fn game_file(o: &Options, rel: &Path) -> Option<PathBuf> {
	let own = o.proj_dir.join(ORIG_DIR).join(rel);
	if own.is_file() {
		return Some(own);
	}
	let g = &o.game_dir;
	if g.as_os_str().is_empty() {
		return None;
	}
	let mut c = vec![g.join(rel), g.join("data").join(rel)];
	if let (Some(first), Some(parent)) = (rel.components().next(), g.parent())
		&& g.file_name().map(|n| n.eq_ignore_ascii_case(first.as_os_str())).unwrap_or(false) {
			c.push(parent.join(rel));
		}
	c.into_iter().find(|p| p.is_file())
}

fn read_text(path: &Path) -> Result<String, String> {
	let b = std::fs::read(path).map_err(|e| lformat!("не удалось прочитать: {e}", "could not read: {e}"))?;
	let b = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b);
	String::from_utf8(b.to_vec()).map_err(|_| tr("файл не в кодировке UTF-8 (в Notepad++: Кодировки → Преобразовать в UTF-8)", "the file is not UTF-8 (in Notepad++: Encoding → Convert to UTF-8)").to_string())
}

#[derive(Default)]
struct Manifest {
	/// relative path (with '/') -> (hash, meta)
	///
	/// относительный путь (с '/') -> (hash, meta)
	map: BTreeMap<String, (u64, String)>,
}

impl Manifest {
	fn load(dir: &Path) -> Manifest {
		let mut m = Manifest::default();
		if let Ok(s) = std::fs::read_to_string(dir.join(MANIFEST)) {
			for line in s.lines() {
				let mut it = line.split('\t');
				if let (Some(p), Some(h)) = (it.next(), it.next())
					&& let Ok(h) = u64::from_str_radix(h, 16) {
						m.map.insert(p.to_string(), (h, it.next().unwrap_or("").to_string()));
					}
			}
		}
		m
	}
	fn save(&self, dir: &Path) {
		let mut s = String::from("");
		for (p, (h, meta)) in &self.map {
			s.push_str(&format!("{p}\t{h:016x}\t{meta}\n"));
		}
		let _ = write_atomic(&dir.join(MANIFEST), s.as_bytes());
	}
}

fn rel_key(rel: &Path) -> String {
	rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

fn meta_get(meta: &str, key: &str) -> Option<usize> {
	meta.split(';').find_map(|kv| kv.strip_prefix(key)?.strip_prefix('=')?.parse().ok())
}

struct Task {
	kind: Kind,
	src: PathBuf,
	rel: PathBuf,
}

fn top_folder(rel: &Path) -> String {
	let mut c = rel.components();
	match (c.next(), c.next()) {
		(Some(a), Some(_)) => a.as_os_str().to_string_lossy().to_string(),
		_ => ".".to_string(),
	}
}

fn run_parallel<F>(tasks: Vec<Task>, sink: &dyn Sink, f: F) -> Summary
where
	F: Fn(&Task) -> Outcome + Sync,
{
	let total = tasks.len();
	let next = AtomicUsize::new(0);
	let done = AtomicUsize::new(0);
	let summary = Mutex::new(Summary::default());
	let full = std::sync::atomic::AtomicBool::new(false);
	let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
	sink.progress(0, total);
	std::thread::scope(|s| {
		for _ in 0..threads {
			s.spawn(|| loop {
				if sink.cancelled() || full.load(Ordering::SeqCst) { break }
				let i = next.fetch_add(1, Ordering::SeqCst);
				let Some(t) = tasks.get(i) else { break };
				let name = rel_key(&t.rel);
				sink.current(&name);
				let t0 = std::time::Instant::now();
				let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(t)))
					.unwrap_or_else(|_| Outcome::Fail(tr("внутренняя ошибка программы (panic)", "internal program error (panic)").into()));
				sink.file_time(&name, t0.elapsed());
				{
					let mut sm = summary.lock().unwrap();
					match &out {
						Outcome::Ok(None) => sm.ok += 1,
						Outcome::Ok(Some(w)) => { sm.ok += 1; sm.warnings += 1; sink.log(&format!("⚠ {name}: {w}")) }
						Outcome::Skip(Some(r)) => { sm.skipped += 1; sink.log(&format!("— {name}: {r}")) }
						Outcome::Skip(None) => sm.skipped += 1,
						Outcome::Fail(e) if disk_full(e) => {
							sm.failed += 1;
							if !full.swap(true, Ordering::SeqCst) {
								sink.log(tr("✖ ДИСК ЗАПОЛНЕН — работа остановлена. Освободите место или выберите папку на другом диске и запустите снова", "✖ DISK FULL: work stopped. Free some space or choose a folder on another disk and run again"));
								sink.log(tr("  (уже готовые файлы останутся, повторный запуск продолжит с того же места).", "  (finished files stay, a new run continues from the same place)."));
							}
						}
						Outcome::Fail(e) => { sm.failed += 1; sink.log(&format!("✖ {name}: {e}")) }
					}
				}
				sink.kind_done(t.kind.label());
				sink.part_done(&top_folder(&t.rel));
				let d = done.fetch_add(1, Ordering::SeqCst) + 1;
				sink.progress(d, total);
			});
		}
	});
	summary.into_inner().unwrap()
}

enum Outcome {
	Ok(Option<String>),
	Skip(Option<String>),
	Fail(String),
}

/// Writes through a temporary file next to it: the old file is replaced only by a finished new one.
///
/// Запись через временный файл рядом: старый файл заменяется только готовым новым.
fn write_atomic(dst: &Path, data: &[u8]) -> std::io::Result<()> {
	let mut name = dst.file_name().map(|n| n.to_os_string()).unwrap_or_default();
	name.push(".part");
	let tmp = dst.with_file_name(name);
	if let Err(e) = std::fs::write(&tmp, data) {
		let _ = std::fs::remove_file(&tmp);
		return Err(e);
	}
	std::fs::rename(&tmp, dst).inspect_err(|_| {
		let _ = std::fs::remove_file(&tmp);
	})
}

fn kinds_enabled(o: &Options) -> Vec<Kind> {
	let mut v = Vec::new();
	if o.scena { v.push(Kind::Scena) }
	if o.tables { v.push(Kind::Table) }
	if o.textures { v.push(Kind::Texture) }
	if o.other { v.push(Kind::Other) }
	if o.other || o.textures { v.push(Kind::Sprite) }
	v
}

fn report(sink: &dyn Sink, what: &str, s: &Summary) {
	sink.log(&lformat!("Готово ({what}): успешно {}, пропущено {}, ошибок {}{}", "Done ({what}): {} ok, {} skipped, {} errors{}",
		s.ok,
		s.skipped,
		s.failed,
		if s.warnings > 0 { lformat!(", предупреждений {}", ", {} warnings", s.warnings) } else { String::new() }
	));
}

fn decompile_run(o: &Options, sink: &dyn Sink) -> Summary {
	let kinds = kinds_enabled(o);
	if kinds.is_empty() {
		sink.log(tr("Не выбран ни один тип файлов.", "No file type selected."));
		return Summary { failed: 1, ..Summary::default() };
	}
	if !o.game_dir.is_dir() {
		sink.log(&lformat!("Папка игры не найдена: {}", "Game folder not found: {}", o.game_dir.display()));
		return Summary { failed: 1, ..Summary::default() };
	}
	if let Err(e) = std::fs::create_dir_all(&o.proj_dir) {
		sink.log(&lformat!("Не удалось создать папку проекта: {e}", "Could not create the project folder: {e}"));
		return Summary { failed: 1, ..Summary::default() };
	}
	if let Some(m) = project_mismatch(o) {
		sink.log(&format!("✖ {m}"));
		return Summary { failed: 1, ..Summary::default() };
	}
	let _ = std::fs::write(o.proj_dir.join(GAME_MARK), o.title.key());

	let mut files = Vec::new();
	walk(&o.game_dir, &mut files);
	if let Some(inc) = &o.include {
		files.retain(|f| top_dir(f, &o.game_dir).map(|t| inc.contains(&t)).unwrap_or(o.other));
	}
	let data_dir = Some(o.game_dir.join("data")).filter(|d| d.is_dir());
	let mut tasks = Vec::new();
	let mut unsupported = Vec::new();
	for f in files {
		let name = file_name(&f);
		let lname = name.to_lowercase();
		let rel = data_rel(&f, &o.game_dir);
		let rel = rel.as_path();
		let stem = stem_of(&name);
		let kind = if lname.ends_with(".bin") && is_in_scena_dir(rel, &o.game_dir) {
			Kind::Scena
		} else if lname.ends_with("._dt") || lname.ends_with(".dt2") || is_monster(&lname) {
			Kind::Table
		} else if lname.ends_with(".itp") {
			Kind::Texture
		} else if data_dir.as_ref().is_none_or(|d| f.starts_with(d)) {
			if lname.ends_with(".itc") { Kind::Sprite } else { Kind::Other }
		} else {
			continue;
		};
		if !kinds.contains(&kind) || !mask_match(&o.mask, &stem) {
			continue;
		}
		if kind == Kind::Table && !dt::is_supported(&stem) {
			unsupported.push(name);
			tasks.push(Task { kind: Kind::Other, src: f.clone(), rel: rel.to_path_buf() });
			continue;
		}
		let out_rel = match kind {
			Kind::Other | Kind::Sprite => rel.to_path_buf(),
			Kind::Scena => rel.with_file_name(format!("{stem}.json")),
			Kind::Table if o.tables_json => rel.with_file_name(format!("{stem}.json")),
			Kind::Table => rel.with_file_name(format!("{stem}.xlsx")),
			Kind::Texture if o.tex_dds => rel.with_file_name(format!("{stem}.dds")),
			Kind::Texture => rel.with_file_name(format!("{stem}.png")),
		};
		tasks.push(Task { kind, src: f.clone(), rel: out_rel });
	}

	let counts = |k: Kind| tasks.iter().filter(|t| t.kind == k).count();
	sink.log(&lformat!("Декомпиляция ({}): {} → {}", "Decompiling ({}): {} → {}",
		o.title.label(),
		o.game_dir.display(),
		o.proj_dir.display()
	));
	if let Some(inc) = &o.include {
		sink.log(&lformat!("  выбрано: {}", "  selected: {}", inc.join(", ")));
	}
	for k in &kinds {
		sink.log(&lformat!("  {}: {} файлов", "  {}: {} files", k.label(), counts(*k)));
	}
	unsupported.sort();
	unsupported.dedup();
	if !unsupported.is_empty() {
		sink.log(&lformat!("  таблицы без поддержки (в проект как есть): {}", "  unsupported tables (copied to the project as is): {}", unsupported.join(", ")));
	}
	if tasks.is_empty() {
		sink.log(tr("Подходящих файлов не найдено. Укажите папку data игры (в ней scena_us, text_us, visual_us…).", "No suitable files found. Choose the game's data folder (it holds scena_us, text_us, visual_us…)."));
		return Summary { failed: 1, ..Summary::default() };
	}

	if let Some(free) = free_space(&o.proj_dir) {
		let need: u64 = tasks.iter().map(|t| (std::fs::metadata(&t.src).map(|m| m.len()).unwrap_or(0) as f64 * unpack_factor(t.kind)) as u64).sum();
		if need > free {
			sink.log(&lformat!("⚠ Может не хватить места: нужно примерно {:.1} ГБ, свободно {:.1} ГБ.", "⚠ There may not be enough space: about {:.1} GB needed, {:.1} GB free.", need as f64 / 1073741824.0, free as f64 / 1073741824.0));
		}
	}
	let manifest = Mutex::new(Manifest::load(&o.proj_dir));
	let layout = Layout::new(&o.proj_dir);
	if layout.sections {
		sink.log(tr("  в проекте есть папки разделов — файлы кладутся в них", "  the project has section folders: files go into them"));
	}
	let mut parts: BTreeMap<String, usize> = BTreeMap::new();
	for t in &tasks {
		*parts.entry(top_folder(&t.rel)).or_default() += 1;
	}
	for (key, n) in &parts {
		let shown = layout.path(Path::new(key)).strip_prefix(&o.proj_dir).map(|p| p.display().to_string()).unwrap_or_else(|_| key.clone());
		sink.plan(key, &shown, *n);
	}
	let summary = run_parallel(tasks, sink, |t| {
		let dst = layout.path(&t.rel);
		let key = rel_key(&t.rel);
		let edited = |dst: &Path, key: &str| -> Option<Outcome> {
			if !dst.exists() || o.overwrite_edited {
				return None;
			}
			let known = manifest.lock().unwrap().map.get(key).map(|a| a.0);
			let cur = std::fs::read(dst).map(|d| fnv(&d)).ok();
			(known != cur).then(|| Outcome::Skip(Some(tr("уже есть и изменён вами — не перезаписан (чтобы перезаписать, включите «Декомпиляция может перезаписать мои правки»)", "already exists and was edited by you: not overwritten (to overwrite, enable 'Decompile may overwrite my edits')").into())))
		};
		if let Some(r) = edited(&dst, &key) {
			return r;
		}
		let data = match std::fs::read(&t.src) {
			Ok(d) => d,
			Err(e) => return Outcome::Fail(lformat!("не удалось прочитать: {e}", "could not read: {e}")),
		};
		if let Some(p) = dst.parent() {
			let _ = std::fs::create_dir_all(p);
		}
		if t.kind != Kind::Other {
			let op = o.proj_dir.join(ORIG_DIR).join(data_rel(&t.src, &o.game_dir));
			if std::fs::read(&op).ok().as_deref() != Some(&data[..]) {
				if let Some(p) = op.parent() {
					let _ = std::fs::create_dir_all(p);
				}
				if let Err(e) = write_atomic(&op, &data) {
					return Outcome::Fail(lformat!("не удалось записать оригинал в {ORIG_DIR}: {e}", "could not write the original to {ORIG_DIR}: {e}"));
				}
			}
		}
		let as_is = |warn: Option<String>| -> Outcome {
			let raw = t.rel.with_file_name(file_name(&t.src));
			let (dst, key) = (layout.path(&raw), rel_key(&raw));
			if let Some(r) = edited(&dst, &key) {
				return r;
			}
			if let Err(e) = write_atomic(&dst, &data) {
				return Outcome::Fail(lformat!("не удалось записать: {e}", "could not write: {e}"));
			}
			manifest.lock().unwrap().map.insert(key, (fnv(&data), RAW.into()));
			Outcome::Ok(warn)
		};
		let failed = |what: String| -> Outcome { if o.keep_failed { as_is(Some(lformat!("{what}, в проекте как есть", "{what}, copied to the project as it is"))) } else { Outcome::Skip(Some(lformat!("{what} — пропущен", "{what}: skipped"))) } };
		let (bytes_written, meta, warn): (Vec<u8>, String, Option<String>) = match t.kind {
			Kind::Scena => match scena::decompile_json(o.title, &data) {
				Ok((text, warn)) => {
					let bytes = text.replace("\r\n", "\n").replace('\n', "\r\n").into_bytes();
					if let Err(e) = write_atomic(&dst, &bytes) { return Outcome::Fail(e.to_string()) }
					(bytes, "scena".into(), warn)
				}
				Err(e) => return failed(lformat!("сцена не разобралась: {e}", "scene not unpacked: {e}")),
			},
			Kind::Table => match if o.tables_json { dt::decompile_json(&data, &stem_of(&file_name(&t.src)), &file_name(&t.src)) } else { dt::decompile_xlsx(&data, &stem_of(&file_name(&t.src)), &file_name(&t.src)) } {
				Ok((book, _n)) => {
					if let Err(e) = write_atomic(&dst, &book) {
						return Outcome::Fail(lformat!("не удалось записать (файл открыт в Excel?): {e}", "could not write (is the file open in Excel?): {e}"));
					}
					(book, "table".into(), None)
				}
				Err(e) => return failed(lformat!("таблица не разобралась: {e}", "table not unpacked: {e}")),
			},
			Kind::Texture => match if o.tex_dds { itp::to_dds(&data) } else { itp::decompile(&data) } {
				Ok(dec) => {
					if let Err(e) = write_atomic(&dst, &dec.png) { return Outcome::Fail(e.to_string()) }
					let old = if dec.old { ";old" } else { "" };
					(dec.png, format!("itp;w={};h={};mips={}{old}", dec.width, dec.height, dec.mips), None)
				}
				Err(e) => return failed(lformat!("текстура не разобралась: {e}", "texture not unpacked: {e}")),
			},
			Kind::Other => return as_is(None),
			Kind::Sprite => {
				let frames = match itp::itc_decode(&data) {
					Ok(f) => f,
					Err(e) => return failed(lformat!("спрайт не разобрался: {e}", "sprite not unpacked: {e}")),
				};
				let names: Vec<(PathBuf, String)> = (0..frames.len()).map(|i| { let r = t.rel.join(format!("{i:03}.png")); (layout.path(&r), rel_key(&r)) }).collect();
				for (p, k) in &names {
					if let Some(r) = edited(p, k) {
						return r;
					}
				}
				if dst.is_file() && !o.overwrite_edited {
					let same = manifest.lock().unwrap().map.get(&key).map(|a| a.0) == std::fs::read(&dst).map(|d| fnv(&d)).ok();
					if !same {
						return Outcome::Skip(Some(tr("уже есть и изменён вами — не перезаписан (чтобы перезаписать, включите «Декомпиляция может перезаписать мои правки»)", "already exists and was edited by you: not overwritten (to overwrite, enable 'Decompile may overwrite my edits')").into()));
					}
				}
				if dst.is_file() {
					let _ = std::fs::remove_file(&dst);
					manifest.lock().unwrap().map.remove(&key);
				}
				if let Err(e) = std::fs::create_dir_all(&dst) {
					return Outcome::Fail(lformat!("не удалось создать папку: {e}", "can't create the folder: {e}"));
				}
				for (i, (png, (p, k))) in frames.iter().zip(&names).enumerate() {
					if let Err(e) = write_atomic(p, png) {
						return Outcome::Fail(lformat!("не удалось записать: {e}", "could not write: {e}"));
					}
					manifest.lock().unwrap().map.insert(k.clone(), (fnv(png), format!("sprite;i={i}")));
				}
				return Outcome::Ok(None);
			}
		};
		manifest.lock().unwrap().map.insert(key, (fnv(&bytes_written), meta));
		Outcome::Ok(warn)
	});
	manifest.into_inner().unwrap().save(&o.proj_dir);
	report(sink, tr("декомпиляция", "decompile"), &summary);
	summary
}

fn compile_run(o: &Options, sink: &dyn Sink) -> Summary {
	let kinds = kinds_enabled(o);
	if kinds.is_empty() {
		sink.log(tr("Не выбран ни один тип файлов.", "No file type selected."));
		return Summary { failed: 1, ..Summary::default() };
	}
	if !o.proj_dir.is_dir() {
		sink.log(&lformat!("Папка проекта не найдена: {}", "Project folder not found: {}", o.proj_dir.display()));
		return Summary { failed: 1, ..Summary::default() };
	}
	if let Some(m) = project_mismatch(o) {
		sink.log(&format!("✖ {m}"));
		return Summary { failed: 1, ..Summary::default() };
	}
	let manifest = Manifest::load(&o.proj_dir);
	let layout = Layout::new(&o.proj_dir);

	let mut files = Vec::new();
	walk(&o.proj_dir, &mut files);
	let mut tasks = Vec::new();
	let mut unchanged = 0usize;
	let mut sprites: BTreeMap<PathBuf, ()> = BTreeMap::new();
	for f in files {
		let name = file_name(&f);
		let lname = name.to_lowercase();
		let rel_buf = layout.logical(&f);
		let rel = rel_buf.as_path();
		let stem = stem_of(&name);
		if name.starts_with("~$") || name.starts_with('.') {
			continue;
		}
		if let Some(only) = &o.build_only
			&& !top_dir(rel, Path::new("")).map(|t| only.contains(&t)).unwrap_or(false) {
				continue;
			}
		if let Some(dir) = rel.parent().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("itc"))) {
			if mask_match(&o.mask, &stem_of(&file_name(dir))) && manifest.map.get(&rel_key(rel)).is_some_and(|(h, _)| std::fs::read(&f).map(|d| fnv(&d)).ok() != Some(*h)) {
				sprites.insert(dir.to_path_buf(), ());
			}
			continue;
		}
		if let Some((h, meta)) = manifest.map.get(&rel_key(rel)) {
			if meta == RAW {
				if mask_match(&o.mask, &stem) && std::fs::read(&f).map(|d| fnv(&d)).ok() != Some(*h) {
					tasks.push(Task { kind: Kind::Other, src: f.clone(), rel: rel.to_path_buf() });
				}
				continue;
			}
			if meta.ends_with(";old") && std::fs::read(&f).map(|d| fnv(&d)).ok() == Some(*h) {
				continue;
			}
		}
		let kind = if lname.ends_with(".png") || lname.ends_with(".dds") {
			Kind::Texture
		} else if lname.ends_with(".xlsx") {
			Kind::Table
		} else if lname.ends_with(".json") {
			let head = std::fs::read(&f).map(|d| String::from_utf8_lossy(&d[..d.len().min(300)]).into_owned()).unwrap_or_default();
			if scena_json::looks_like(&head) {
				Kind::Scena
			} else if dt::looks_like_table_json(&head) {
				Kind::Table
			} else {
				continue;
			}
		} else if lname.ends_with(".txt") {
			let head = std::fs::read(&f).map(|d| String::from_utf8_lossy(&d[..d.len().min(200)]).into_owned()).unwrap_or_default();
			if scena::looks_like_scena_text(&head) {
				Kind::Scena
			} else if dt::looks_like_table_text(&head) {
				Kind::Table
			} else {
				continue;
			}
		} else {
			continue;
		};
		if !kinds.contains(&kind) || !mask_match(&o.mask, &stem) {
			continue;
		}
		let key = rel_key(rel);
		if o.only_changed
			&& kind != Kind::Texture
			&& let Some((h, _)) = manifest.map.get(&key)
				&& std::fs::read(&f).map(|d| fnv(&d)).ok() == Some(*h) {
					unchanged += 1;
					continue;
				}
		let ext = match kind {
			Kind::Scena => "bin",
			Kind::Table if stem.to_lowercase().starts_with("monsnote") => "dt2",
			Kind::Table if is_monster(&format!("{}.dat", stem.to_lowercase())) => "dat",
			Kind::Table => "_dt",
			Kind::Texture => "itp",
			Kind::Other | Kind::Sprite => continue,
		};
		let out_rel = rel.with_file_name(format!("{stem}.{ext}"));
		tasks.push(Task { kind, src: f.clone(), rel: out_rel });
	}

	for dir in sprites.into_keys() {
		tasks.push(Task { kind: Kind::Sprite, src: layout.path(&dir), rel: dir });
	}
	sink.log(&lformat!("Сборка: {} → {}", "Building: {} → {}", o.proj_dir.display(), o.out_dir.display()));
	if let Some(only) = &o.build_only {
		sink.log(&lformat!("  выбрано: {}", "  selected: {}", only.join(", ")));
	}
	for k in &kinds {
		sink.log(&lformat!("  {}: {} файлов", "  {}: {} files", k.label(), tasks.iter().filter(|t| t.kind == *k).count()));
	}
	if o.only_changed && unchanged > 0 {
		sink.log(&lformat!("  без изменений (пропущены): {unchanged}", "  unchanged (skipped): {unchanged}"));
	}
	if tasks.is_empty() {
		sink.log(tr("Нечего собирать.", "Nothing to build."));
		return Summary::default();
	}
	if o.check {
		crate::crossbell::compare::set_ed7(Some(o.title));
		let list: Vec<(String, PathBuf, PathBuf)> = tasks
			.iter()
			.filter(|t| matches!(t.kind, Kind::Scena | Kind::Table))
			.filter_map(|t| game_file(o, &t.rel).map(|en| (rel_key(&layout.logical(&t.src)), en, t.src.clone())))
			.collect();
		let found = if list.is_empty() { Vec::new() } else { crate::crossbell::compare::check_files(&list) };
		if !found.is_empty() {
			log_check(sink, &found);
			return Summary { check: found, ..Summary::default() };
		}
	}
	if let Err(e) = std::fs::create_dir_all(&o.out_dir) {
		sink.log(&lformat!("Не удалось создать папку для результата: {e}", "Could not create the output folder: {e}"));
		return Summary { failed: 1, ..Summary::default() };
	}
	if let Some(free) = free_space(&o.out_dir) {
		let need: u64 = tasks.iter().map(|t| (std::fs::metadata(&t.src).map(|m| m.len()).unwrap_or(0) as f64 / unpack_factor(t.kind)) as u64).sum();
		if free < need + (need >> 5) {
			sink.log(&lformat!("✖ НЕ ХВАТИТ МЕСТА: собранные файлы займут примерно {:.1} ГБ, а на диске папки для собранного свободно {:.1} ГБ. Сборка не начиналась — освободите место или выберите другую папку.", "✖ NOT ENOUGH SPACE: the built files will take about {:.1} GB, but the disk of the output folder has {:.1} GB free. The build did not start. Free some space or choose another folder.", need as f64 / 1073741824.0, free as f64 / 1073741824.0));
			return Summary { failed: 1, ..Summary::default() };
		}
	}

	let mut parts: BTreeMap<String, usize> = BTreeMap::new();
	for t in &tasks {
		*parts.entry(top_folder(&t.rel)).or_default() += 1;
	}
	for (key, n) in &parts {
		sink.plan(key, key, *n);
	}
	let summary = run_parallel(tasks, sink, |t| {
		let dst = o.out_dir.join(&t.rel);
		if let Some(p) = dst.parent() {
			let _ = std::fs::create_dir_all(p);
		}
		let fname = file_name(&t.src);
		let (data, warn) = match t.kind {
			Kind::Scena => {
				let src = match read_text(&t.src) { Ok(s) => s, Err(e) => return Outcome::Fail(e) };
				match scena::compile_any(&src, &fname) {
					Ok((d, w)) => (d, if w.is_empty() { None } else { Some(w.join("")) }),
					Err(e) => return Outcome::Fail(e),
				}
			}
			Kind::Table if fname.to_lowercase().ends_with(".xlsx") => {
				let book = match std::fs::read(&t.src) { Ok(d) => d, Err(e) => return Outcome::Fail(lformat!("не удалось прочитать (закройте файл в Excel?): {e}", "could not read (close the file in Excel?): {e}")) };
				let orig = game_file(o, &t.rel).and_then(|p| std::fs::read(p).ok());
				let res = match &orig {
					Some(or) => dt::compile_xlsx_checked(&book, or, &stem_of(&file_name(&t.rel))),
					None => dt::compile_xlsx(&book).map(|d| (d, Vec::new())),
				};
				match res {
					Ok((d, fixed)) if fixed.is_empty() => (d, None),
					Ok((d, fixed)) => (d, Some(lformat!("служебное переводить нельзя — оставлено как в оригинале: {}", "service fields must not be translated, left as in the original: {}", fixed.join("; ")))),
					Err(e) => return Outcome::Fail(e),
				}
			}
			Kind::Table if fname.to_lowercase().ends_with(".json") => {
				let json = match std::fs::read(&t.src) { Ok(d) => d, Err(e) => return Outcome::Fail(e.to_string()) };
				match dt::compile_json(&json) {
					Ok(d) => (d, None),
					Err(e) => return Outcome::Fail(e),
				}
			}
			Kind::Table => {
				let src = match read_text(&t.src) { Ok(s) => s, Err(e) => return Outcome::Fail(e) };
				match dt::compile(&src) {
					Ok(d) => (d, None),
					Err(e) => return Outcome::Fail(e),
				}
			}
			Kind::Texture => {
				let png = match std::fs::read(&t.src) { Ok(d) => d, Err(e) => return Outcome::Fail(e.to_string()) };
				let key = rel_key(&layout.logical(&t.src));
				let meta = manifest.map.get(&key).map(|a| a.1.clone()).unwrap_or_default();
				let mips = meta_get(&meta, "mips").unwrap_or(0);
				let expect = meta_get(&meta, "w").zip(meta_get(&meta, "h"));
				let res = if t.src.extension().is_some_and(|e| e.eq_ignore_ascii_case("dds")) { itp::compile_dds(&png, mips, expect) } else { itp::compile(&png, mips, expect) };
				match res {
					Ok(r) => r,
					Err(e) => return Outcome::Fail(e),
				}
			}
			Kind::Other => match std::fs::read(&t.src) {
				Ok(d) => (d, None),
				Err(e) => return Outcome::Fail(lformat!("не удалось прочитать: {e}", "could not read: {e}")),
			},
			Kind::Sprite => {
				let Some(orig) = game_file(o, &t.rel).and_then(|p| std::fs::read(p).ok()) else {
					return Outcome::Fail(tr("нужен файл игры: укажите папку игры, из него берётся всё, кроме изменённых кадров", "the game file is needed: set the game folder, everything except the changed frames comes from it").into());
				};
				let mut edited = Vec::new();
				for (key, (h, meta)) in manifest.map.range(rel_key(&t.rel) + "/"..) {
					if !key.starts_with(&(rel_key(&t.rel) + "/")) {
						break;
					}
					let Some(i) = meta_get(meta, "i") else { continue };
					let png = match std::fs::read(layout.path(Path::new(key))) {
						Ok(d) => d,
						Err(e) => return Outcome::Fail(lformat!("не удалось прочитать кадр {key}: {e}", "can't read frame {key}: {e}")),
					};
					if fnv(&png) != *h {
						edited.push((i, png));
					}
				}
				match itp::itc_replace(&orig, &edited) {
					Ok(d) => (d, None),
					Err(e) => return Outcome::Fail(e),
				}
			}
		};
		if let Err(e) = write_atomic(&dst, &data) {
			return Outcome::Fail(lformat!("не удалось записать {}: {e}", "could not write {}: {e}", dst.display()));
		}
		if std::fs::read(&dst).ok().as_deref() != Some(&data[..]) {
			return Outcome::Fail(tr("файл записан с ошибкой — соберите заново; если повторится, проверьте диск", "the file was written with an error: build again; if it repeats, check the disk").into());
		}
		let out_name = file_name(&dst);
		let back = match t.kind {
			Kind::Scena => scena::decompile_json(o.title, &data).map(|_| ()),
			Kind::Table if dt::is_supported(&stem_of(&out_name)) => dt::decompile_xlsx(&data, &stem_of(&out_name), &out_name).map(|_| ()),
			_ => Ok(()),
		};
		if let Err(e) = back {
			return Outcome::Fail(lformat!("собранный файл не разбирается обратно — игра может его не прочитать: {e}", "the built file can't be parsed back, the game may not read it: {e}"));
		}
		Outcome::Ok(warn)
	});
	report(sink, tr("сборка", "build"), &summary);
	summary
}

/// First folder of a path relative to base (lowercase); None if the file is directly in base.
///
/// Первая папка пути относительно base (нижний регистр); None — файл лежит прямо в base.
fn top_dir(f: &Path, base: &Path) -> Option<String> {
	let rel = f.strip_prefix(base).ok()?;
	let mut c = rel.components();
	let first = c.next()?;
	c.next()?;
	Some(first.as_os_str().to_string_lossy().to_lowercase())
}

/// Data folder of the game (or project): what is in it.
///
/// Папка data игры (или проекта): что в ней есть.
#[derive(Clone, Debug, Default)]
pub struct Ed7Folder {
	/// key for Options::include / build_only (folder name, lowercase)
	///
	/// ключ для Options::include / build_only (имя папки, нижний регистр)
	pub key: String,
	pub name: String,
	pub scenes: usize,
	pub tables: usize,
	pub textures: usize,
	/// .itc sprites: a folder of PNG frames in the project
	///
	/// спрайты .itc: в проекте папка с кадрами PNG
	pub sprites: usize,
	/// tables in the .dt2 format (the others are ._dt)
	///
	/// из таблиц: в формате .dt2 (остальные ._dt)
	pub dt2: usize,
	/// tables with _us in the name (English) and the others, to show the language of a folder like monsnote
	///
	/// из таблиц: файлы с _us в имени (английские) и остальные, чтобы показать язык папки вроде monsnote
	pub tables_us: usize,
	/// files that are in the project as they are
	///
	/// файлы, которые лежат в проекте как есть
	pub others: usize,
	pub size: u64,
	/// approximate size after decompiling: scenes in JSON ×4.3, tables in .xlsx ×1.3, textures in PNG ×1.5
	/// (measured on Trails from Zero)
	///
	/// примерный размер после разборки: сцены в JSON ×4,3, таблицы в .xlsx ×1,3, текстуры в PNG ×1,5
	/// (замерено на Trails from Zero)
	pub unpacked: u64,
	/// build: roughly how much building the changed files will write (back to the game file sizes)
	///
	/// сборка: сколько примерно запишет сборка изменённых файлов (обратно к размерам файлов игры)
	pub out_size: u64,
	/// build: files changed since decompiling (or new)
	///
	/// сборка: файлы, изменённые после декомпиляции (или новые)
	pub changed: usize,
}

/// Sections of the "What to decompile" / "What to build" windows (in the same order as in the window). If the project
/// folder has a folder with such a name, the project is laid out by section: "<project>\Text for translation\scena_us\…"
/// instead of "<project>\scena_us\…".
///
/// Разделы окон «Что разбирать» / «Что собрать» (в том же порядке, что в окне). Если в папке проекта есть папка
/// с таким именем, проект разложен по разделам: «<проект>\Текст для перевода\scena_us\…» вместо «<проект>\scena_us\…».
pub const SECTIONS: [&str; 12] = [
	"Text for translation",
	"Interface and menus",
	"Mini-games and notes",
	"Pictures",
	"Portraits",
	"Battle and effects",
	"Characters and monsters",
	"Maps",
	"Voices",
	"Music and sounds",
	"Video",
	"Other",
];

/// Section of a data folder by name (the English *_us one goes into the same section as the Japanese one): index in SECTIONS.
///
/// Раздел папки data по имени (английская *_us — в тот же раздел, что японская): номер в SECTIONS.
pub fn section_of(folder: &str) -> usize {
	match folder.to_lowercase().trim_end_matches("_us") {
		"scena" | "text" | "story" | "monsnote" => 0,
		"system" | "visual" | "campimg" | "etc" | "savefile" | "cursors" | "icon" | "ss" | "localization" => 1,
		"minigame" | "cooking" | "fishnote" | "friend" => 2,
		"extra" => 3,
		"face" => 4,
		"battle" | "effect" => 5,
		"chr" | "apl" | "monster" => 6,
		"map" | "map_textures" | "map_textures_original" | "ent" | "ops" | "pme" => 7,
		"voice" => 8,
		"bgm" | "se" => 9,
		"movie" => 10,
		_ => 11,
	}
}

/// The project folder has section folders.
///
/// В папке проекта есть папки разделов.
pub fn uses_sections(proj: &Path) -> bool {
	SECTIONS.iter().any(|s| proj.join(s).is_dir())
}

/// Where the project files are: right in the project folder or in section folders.
///
/// Где лежат файлы проекта: прямо в папке проекта или в папках разделов.
pub struct Layout {
	pub proj: PathBuf,
	/// the project has at least one section folder
	///
	/// в проекте есть хотя бы одна папка раздела
	pub sections: bool,
}

impl Layout {
	pub fn new(proj: &Path) -> Layout {
		Layout { proj: proj.to_path_buf(), sections: SECTIONS.iter().any(|s| proj.join(s).is_dir()) }
	}

	/// Project file by its path without the section ("scena_us\c0100.json"). A folder that already is in some section
	/// (or right in the project) stays there; a new one goes into its own section.
	///
	/// Файл проекта по пути без раздела («scena_us\c0100.json»). Папка, которая уже лежит в каком-то
	/// разделе (или прямо в проекте), там и остаётся; новая — в свой раздел.
	pub fn path(&self, rel: &Path) -> PathBuf {
		if !self.sections {
			return self.proj.join(rel);
		}
		let Some(first) = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_string()) else { return self.proj.join(rel) };
		if let Some(s) = SECTIONS.iter().find(|s| self.proj.join(s).join(&first).exists()) {
			return self.proj.join(s).join(rel);
		}
		if self.proj.join(&first).exists() {
			return self.proj.join(rel);
		}
		self.proj.join(SECTIONS[section_of(&first)]).join(rel)
	}

	/// Path of a project file without the project folder and the section.
	///
	/// Путь файла проекта без папки проекта и раздела.
	pub fn logical(&self, f: &Path) -> PathBuf {
		let rel = f.strip_prefix(&self.proj).unwrap_or(f);
		if self.sections
			&& let Some(first) = rel.components().next()
			&& SECTIONS.iter().any(|s| first.as_os_str() == *s) {
				return rel.strip_prefix(first.as_os_str()).unwrap_or(rel).to_path_buf();
			}
		rel.to_path_buf()
	}

	/// Game folders in the project (scena_us, text…): both right in the project and in section folders.
	///
	/// Папки игры в проекте (scena_us, text…): и прямо в проекте, и в папках разделов.
	pub fn folders(&self) -> Vec<PathBuf> {
		let mut v = Vec::new();
		for d in subdirs(&self.proj) {
			if self.sections && SECTIONS.iter().any(|s| file_name(&d) == *s) {
				v.extend(subdirs(&d));
			} else {
				v.push(d);
			}
		}
		v
	}
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
	let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
	v.sort();
	v.retain(|p| {
		let n = file_name(p);
		!n.starts_with('.') && !n.starts_with("_backup") && n != MOD_DIR && n != ORIG_DIR
	});
	v
}

/// Data folders of the game with dialogues, tables and textures.
///
/// Папки data игры с диалогами, таблицами и текстурами.
pub fn scan_game_ed7(data: &Path) -> Vec<Ed7Folder> {
	let mut out = Vec::new();
	for d in subdirs(data) {
		let name = file_name(&d);
		let scena = name.to_lowercase().starts_with("scena");
		let mut files = Vec::new();
		walk(&d, &mut files);
		let mut f = Ed7Folder { key: name.to_lowercase(), name: name.clone(), ..Default::default() };
		for p in files {
			let l = file_name(&p).to_lowercase();
			if l.ends_with("._dt") || l.ends_with(".dt2") {
				f.dt2 += usize::from(l.ends_with(".dt2"));
				f.tables_us += usize::from(l.split('.').next().unwrap_or("").ends_with("_us"));
			}
			let (n, k) = if l.ends_with(".bin") && scena {
				(&mut f.scenes, 4.3)
			} else if l.ends_with("._dt") || l.ends_with(".dt2") {
				(&mut f.tables, 1.3)
			} else if l.ends_with(".itp") {
				(&mut f.textures, 1.5)
			} else if l.ends_with(".itc") {
				(&mut f.sprites, 1.5)
			} else {
				(&mut f.others, 1.0)
			};
			*n += 1;
			let sz = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
			f.size += sz;
			f.unpacked += (sz as f64 * k) as u64;
		}
		out.push(f);
	}
	out
}

/// Project folders and how many files in them changed since decompiling.
///
/// Папки проекта и сколько файлов в них изменено после декомпиляции.
pub fn scan_project_ed7(proj: &Path) -> Vec<Ed7Folder> {
	let manifest = Manifest::load(proj);
	let layout = Layout::new(proj);
	let mut out = Vec::new();
	for d in layout.folders() {
		let name = file_name(&d);
		let mut files = Vec::new();
		walk(&d, &mut files);
		let mut f = Ed7Folder { key: name.to_lowercase(), name: name.clone(), ..Default::default() };
		let mut sprites: HashSet<PathBuf> = HashSet::new();
		let mut changed_sprites: HashSet<PathBuf> = HashSet::new();
		for p in files {
			let fname = file_name(&p);
			if fname.starts_with("~$") || fname.starts_with('.') {
				continue;
			}
			let l = fname.to_lowercase();
			if l.ends_with(".xlsx") {
				f.dt2 += usize::from(l.starts_with("monsnote"));
				f.tables_us += usize::from(l.trim_end_matches(".xlsx").ends_with("_us"));
			}
			let sprite = p.parent().filter(|d| file_name(d).to_lowercase().ends_with(".itc")).map(Path::to_path_buf);
			let raw = manifest.map.get(&rel_key(&layout.logical(&p))).is_some_and(|a| a.1 == RAW);
			let (n, k) = if raw {
				(&mut f.others, 1.0)
			} else if let Some(d) = &sprite {
				let n = usize::from(sprites.insert(d.clone()));
				f.sprites += n;
				let sz = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
				f.size += sz;
				let key = rel_key(&layout.logical(&p));
				let same = manifest.map.get(&key).is_some_and(|(h, _)| std::fs::read(&p).map(|x| fnv(&x)).ok() == Some(*h));
				if !same {
					if changed_sprites.insert(d.clone()) {
						f.changed += 1;
					}
					f.out_size += (sz as f64 / 1.5) as u64;
				}
				continue;
			} else if l.ends_with(".json") {
				(&mut f.scenes, 4.3)
			} else if l.ends_with(".xlsx") {
				(&mut f.tables, 1.3)
			} else if l.ends_with(".png") {
				(&mut f.textures, 1.5)
			} else {
				continue;
			};
			*n += 1;
			let sz = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
			f.size += sz;
			let key = rel_key(&layout.logical(&p));
			let same = match manifest.map.get(&key) {
				Some((h, _)) => std::fs::read(&p).map(|d| fnv(&d)).ok() == Some(*h),
				None => false,
			};
			if !same {
				f.changed += 1;
				f.out_size += (sz as f64 / k) as u64;
			}
		}
		out.push(f);
	}
	out
}

/// The disk is full (Windows: os error 112, Linux: 28).
///
/// Диск переполнен (Windows: os error 112, Linux: 28).
pub(crate) fn disk_full(msg: &str) -> bool {
	msg.contains("os error 112") || msg.contains("os error 28") || msg.to_lowercase().contains("no space left")
}

/// Writes to the log what is broken (the first 30) and what to do.
///
/// В журнал: что сломано (первые 30) и что делать.
pub fn log_check(sink: &dyn Sink, found: &[String]) {
	sink.log(&lformat!("✖ Сборка остановлена: в переводе сломаны служебные коды или подстановки — {}:", "✖ Build stopped: service codes or placeholders are broken in the translation: {}:", found.len()));
	for f in found.iter().take(30) {
		sink.log(&format!("  · {f}"));
	}
	if found.len() > 30 {
		sink.log(&lformat!("  … и ещё {}", "  … and {} more", found.len() - 30));
	}
	sink.log(tr("  Исправьте их (подробно — во вкладке «Проверки» Сверки) или соберите всё равно.", "  Fix them (details are in the Checks tab of CrossbellCompare) or build anyway."));
}

/// Free space on the disk of a path (or of its nearest existing folder).
///
/// Свободное место на диске, где лежит путь (или его ближайшая существующая папка).
pub fn free_space(path: &Path) -> Option<u64> {
	let mut p = path.to_path_buf();
	while !p.exists() {
		p = p.parent()?.to_path_buf();
	}
	#[cfg(windows)]
	{
		use std::os::windows::ffi::OsStrExt;
		let w: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
		let mut free: u64 = 0;
		let ok = unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(w.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
		if ok != 0 { Some(free) } else { None }
	}
	#[cfg(not(windows))]
	{
		let out = std::process::Command::new("df").arg("-k").arg(&p).output().ok()?;
		let s = String::from_utf8_lossy(&out.stdout);
		s.lines().nth(1)?.split_whitespace().nth(3)?.parse::<u64>().ok().map(|k| k * 1024)
	}
}
#[test]
fn include_keeps_only_selected_folders() {
	struct Quiet;
	impl Sink for Quiet {
		fn log(&self, _: &str) {}
		fn progress(&self, _: usize, _: usize) {}
	}
	let d = std::env::temp_dir().join(format!("inc_ed7_{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&d);
	let game = d.join("Trails from Zero").join("data");
	for f in ["extra/a.txt", "monster/b.txt", "visual/c.txt", "scena_us/d.txt"] {
		let p = game.join(f);
		std::fs::create_dir_all(p.parent().unwrap()).unwrap();
		std::fs::write(p, b"x").unwrap();
	}
	let proj = d.join("proj");
	let o = Options { title: Title::Zero, game_dir: game, proj_dir: proj.clone(), out_dir: d.join("out"), scena: true, tables: true, textures: true, other: true, keep_failed: true, tex_dds: false, tables_json: false, check: false, mask: String::new(), only_changed: true, overwrite_edited: false, include: Some(vec!["visual".into(), "scena_us".into()]), build_only: None };
	let s = decompile(&o, &Quiet);
	let mut got = Vec::new();
	walk(&proj, &mut got);
	let mut got: Vec<String> = got.iter().filter(|p| !file_name(p).starts_with('.')).map(|p| rel_key(p.strip_prefix(&proj).unwrap())).collect();
	got.sort();
	let _ = std::fs::remove_dir_all(&d);
	assert_eq!(got, ["scena_us/d.txt", "visual/c.txt"], "result: {}", s.ok);
}
#[test]
fn project_keeps_its_game() {
	struct Quiet;
	impl Sink for Quiet {
		fn log(&self, _: &str) {}
		fn progress(&self, _: usize, _: usize) {}
	}
	let d = std::env::temp_dir().join(format!("mark_ed7_{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&d);
	let (game, proj) = (d.join("game"), d.join("proj"));
	std::fs::create_dir_all(game.join("text")).unwrap();
	let mut o = Options { title: Title::Azure, game_dir: game, proj_dir: proj.clone(), out_dir: d.join("out"), scena: true, tables: true, textures: true, other: true, keep_failed: true, tex_dds: false, tables_json: false, check: false, mask: String::new(), only_changed: true, overwrite_edited: false, include: None, build_only: None };
	assert_eq!(decompile(&o, &Quiet).failed, 1);
	assert_eq!(project_game(&proj), Some(Title::Azure));
	o.title = Title::Zero;
	assert_eq!(decompile(&o, &Quiet).failed, 1, "разобрать другую игру в ту же папку нельзя");
	assert_eq!(compile(&o, &Quiet).failed, 1, "собрать проект как другую игру нельзя");
	assert_eq!(project_game(&proj), Some(Title::Azure));
	let _ = std::fs::remove_dir_all(&d);
}




/// Passes the log on (to the window or the console) and keeps the lines, to save them to a file on errors.
///
/// Передаёт журнал дальше (в окно или консоль) и запоминает строки — чтобы при ошибках сохранить его в файл.
struct Recorder<'a> {
	inner: &'a dyn Sink,
	lines: std::sync::Mutex<Vec<String>>,
	times: std::sync::Mutex<Vec<(String, std::time::Duration)>>,
}

impl Sink for Recorder<'_> {
	fn log(&self, s: &str) {
		self.lines.lock().unwrap().push(s.to_string());
		self.inner.log(s)
	}
	fn progress(&self, done: usize, total: usize) {
		self.inner.progress(done, total)
	}
	fn cancelled(&self) -> bool {
		self.inner.cancelled()
	}
	fn current(&self, name: &str) {
		self.inner.current(name)
	}
	fn file_time(&self, name: &str, d: std::time::Duration) {
		self.times.lock().unwrap().push((name.to_string(), d));
		self.inner.file_time(name, d)
	}
	fn kind_done(&self, kind: &str) {
		self.inner.kind_done(kind)
	}
	fn plan(&self, key: &str, shown: &str, files: usize) {
		self.inner.plan(key, shown, files)
	}
	fn part_done(&self, key: &str) {
		self.inner.part_done(key)
	}
}

fn with_error_log(action: &str, o: &Options, sink: &dyn Sink, run: impl FnOnce(&dyn Sink) -> Summary) -> Summary {
	let _ = o;
	let rec = Recorder { inner: sink, lines: std::sync::Mutex::new(Vec::new()), times: std::sync::Mutex::new(Vec::new()) };
	let started = std::time::Instant::now();
	let s = run(&rec);
	let lines = rec.lines.into_inner().unwrap_or_default();
	let times = rec.times.into_inner().unwrap_or_default();
	let force = s.failed > 0 || !s.check.is_empty();
	let _ = crate::error_log::append_run("CrossbellTool", action, o.title.label(), &lines, &times, started.elapsed());
	if let Some(p) = crate::error_log::save("CrossbellTool", action, o.title.label(), &lines, force) {
		sink.log(&lformat!("Журнал с ошибками и предупреждениями: {}", "Log with errors and warnings: {}", p.display()));
	}
	s
}


/// After decompiling, removes empty section folders: the By section step creates all of them in advance (that is how
/// decompiling knows to sort by section), while the files go into one or two. Folders with files are left alone.
///
/// После разборки — убрать пустые папки разделов: шаг «По разделам» создаёт их все заранее (по ним разборка
/// понимает, что раскладывать по разделам), а файлы ложатся в одну-две. С файлами — не трогаются.
fn drop_empty_sections(proj: &Path) {
	for s in SECTIONS {
		let _ = std::fs::remove_dir(proj.join(s));
	}
}
fn exe_root(dir: &Path) -> PathBuf {
	if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("data")) {
		dir.parent().map(Path::to_path_buf).unwrap_or_else(|| dir.to_path_buf())
	} else {
		dir.to_path_buf()
	}
}

fn mod_files(dir: &Path) -> Vec<(PathBuf, String)> {
	let is_game = std::fs::read_dir(dir).map(|rd| rd.flatten().any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")))).unwrap_or(true);
	if is_game {
		return Vec::new();
	}
	let mut v = Vec::new();
	walk(dir, &mut v);
	v.into_iter()
		.filter_map(|f| {
			let r = f.strip_prefix(dir).ok()?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
			let l = r.to_lowercase();
			let ext = l.rsplit_once('.').map_or("", |x| x.1);
			(matches!(ext, "dll" | "asi" | "ini") && !l.starts_with("data/") && !l.split('/').any(|s| s.starts_with('.') || s.starts_with('_'))).then_some((f, r))
		})
		.collect()
}

fn copy_files(files: &[(PathBuf, String)], to: &Path, sink: &dyn Sink) -> usize {
	let mut n = 0;
	for (f, rel) in files {
		let dst = to.join(rel.split('/').collect::<PathBuf>());
		if std::path::absolute(f).ok() == std::path::absolute(&dst).ok() {
			continue;
		}
		let _ = std::fs::create_dir_all(dst.parent().unwrap_or(to));
		match std::fs::copy(f, &dst) {
			Ok(_) => n += 1,
			Err(e) => sink.log(&format!("⚠ {}: {e}", dst.display())),
		}
	}
	n
}

/// Decompile, with a run log.
///
/// Декомпиляция (с журналом запуска).
pub fn decompile(o: &Options, sink: &dyn Sink) -> Summary {
	let r = with_error_log(tr("разборка", "decompile"), o, sink, |s| {
		let r = decompile_run(o, s);
		if !s.cancelled() && o.proj_dir.is_dir() {
			let files = mod_files(&exe_root(&o.game_dir));
			if !files.is_empty() {
				let n = copy_files(&files, &o.proj_dir.join(MOD_DIR), s);
				s.log(&lformat!("Файлы русификатора ({n}: {}) скопированы как есть в «{MOD_DIR}» — при сборке лягут обратно рядом с data", "Translation patch files ({n}: {}) copied as they are to \"{MOD_DIR}\": the build puts them back next to data", files.iter().map(|x| x.1.replace('/', "\\")).collect::<Vec<_>>().join(", ")));
			}
		}
		r
	});
	drop_empty_sections(&o.proj_dir);
	r
}

/// Build, with a run log.
///
/// Сборка (с журналом запуска).
pub fn compile(o: &Options, sink: &dyn Sink) -> Summary {
	with_error_log(tr("сборка", "build"), o, sink, |s| {
		let r = compile_run(o, s);
		let md = o.proj_dir.join(MOD_DIR);
		if md.is_dir() && !s.cancelled() {
			let mut v = Vec::new();
			walk_mod(&md, &mut v);
			let files: Vec<(PathBuf, String)> = v.into_iter().filter_map(|f| { let r = f.strip_prefix(&md).ok()?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"); Some((f, r)) }).collect();
			let to = exe_root(&o.out_dir);
			let n = copy_files(&files, &to, s);
			s.log(&lformat!("Файлы русификатора: {n} скопировано в {} (рядом с exe игры)", "Translation patch files: {n} copied to {} (next to the game exe)", to.display()));
		}
		r
	})
}

pub fn extract(o: &Options, sink: &dyn Sink) -> Summary {
	with_error_log(tr("извлечение", "extraction"), o, sink, |s| {
		let mut sum = Summary::default();
		if o.mask.trim().is_empty() {
			s.log(tr("Укажите маску (--mask c0100*,t_town): извлекаются только файлы по маске.", "Give a mask (--mask c0100*,t_town): only files matching it are extracted."));
			sum.failed = 1;
			return sum;
		}
		let mut v = Vec::new();
		walk(&o.game_dir, &mut v);
		v.retain(|f| {
			let n = file_name(f).to_lowercase();
			mask_match(&o.mask, n.split('.').next().unwrap_or(&n)) || mask_match(&o.mask, &n)
		});
		for (i, f) in v.iter().enumerate() {
			if s.cancelled() {
				break;
			}
			let rel = f.strip_prefix(&o.game_dir).unwrap_or(f);
			let dst = o.proj_dir.join(rel);
			let r = dst.parent().map(std::fs::create_dir_all).transpose().and_then(|_| std::fs::copy(f, &dst));
			match r {
				Ok(_) => sum.ok += 1,
				Err(e) => {
					sum.failed += 1;
					s.log(&format!("✖ {}: {e}", rel.display()));
				}
			}
			s.progress(i + 1, v.len());
		}
		s.log(&lformat!("Извлечено как есть: {} файлов в {}", "Extracted as they are: {} files to {}", sum.ok, o.proj_dir.display()));
		sum
	})
}

fn walk_mod(dir: &Path, out: &mut Vec<PathBuf>) {
	let Ok(rd) = std::fs::read_dir(dir) else { return };
	for e in rd.flatten() {
		let p = e.path();
		if p.is_dir() && e.file_name() == ORIG_DIR { continue }
		if p.is_dir() { walk_mod(&p, out) } else { out.push(p) }
	}
}
