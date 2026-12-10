#![cfg_attr(windows, windows_subsystem = "windows")]
//! CrossbellTool: decompiles and builds the files of Trails from Zero and Trails to Azure. Without parameters it opens the window; with parameters it is a command line tool.
//!
//! CrossbellTool — разборка и сборка файлов Trails from Zero и Trails to Azure. Без параметров открывается окно; с параметрами — командная строка.

#[allow(unused_imports)]
use crossbell_tool::{leprintln, lformat, lprintln};
#[allow(unused_imports)]
use crossbell_tool::lang::tr;

use crossbell_tool::crossbell::{dt, font, itp, jobs, scena, scena_json};
#[allow(unused_macros)]
macro_rules! trf {
	($ru:literal, $en:literal $(, $a:expr)* $(,)?) => {
		if crate::gui_common::ui_en() { format!($en $(, $a)*) } else { format!($ru $(, $a)*) }
	};
}
mod cli_common;
mod gui_common;
mod crossbell_gui;
mod crossbell_pick;

use std::path::PathBuf;
use scena::Title;

struct Console;
fn say(a: std::fmt::Arguments) {
	use std::io::Write;
	let _ = writeln!(std::io::stdout(), "{a}");
}

impl jobs::Sink for Console {
	fn log(&self, s: &str) { say(format_args!("{s}")) }
	fn progress(&self, d: usize, t: usize) { say(format_args!("@всего {d}/{t}")) }
	fn kind_done(&self, kind: &str) {
		if !kind.is_empty() {
			say(format_args!("@вид {kind}"))
		}
	}
	fn plan(&self, key: &str, shown: &str, files: usize) {
		say(format_args!("@папка {files}\t{key}\t{shown}"))
	}
	fn part_done(&self, key: &str) {
		say(format_args!("@файл {key}"))
	}
}

const USAGE: &str = "\
CrossbellTool: decompiles and builds the files of Trails from Zero / Trails to Azure

Without parameters, the program window opens.

Command line:
  CrossbellTool decompile --title zero|azure --game <game folder> --proj <project folder>
                       [--types scena,tables,textures,other] [--mask c0100,t_town] [--overwrite] [--dds]
  CrossbellTool compile   --proj <project folder> --out <output folder>
                       [--types ...] [--mask ...] [--all] [--no-check]
  (--dds keeps textures as .dds without re-encoding instead of .png; the build understands both)
  CrossbellTool extract   --game <data folder> --proj <folder> --mask c0100*   files as they are, not decompiled
  CrossbellTool roundtrip <folder> [--title zero|azure] decompile and build every scene .bin and ._dt/.dt2, compare
  CrossbellTool file <file>      one file: .bin/._dt/.dt2/.itp -> .json/.xlsx/.png and back;
                                .itc -> folder <name>_frames with frames, folder -> <name>_new.itc
                                (.bin needs --game; a folder needs <name>.itc next to it)
  CrossbellTool ttf <font.itf | font.json> --ttf <font.ttf|.otf> [--chars ru|all|<letters>] [--codes unicode|sjis-ru]
                              letters from a .ttf (FontCreator) at the game font size: <name>_ttf.itf for the game
                                and <name>_ttf.png + <name>_ttf.json for editing and the book editor;
                                --chars ru (default): Russian letters and « » — – … №; --codes sjis-ru:
                                Russian letters on single-byte SJIS codes (capitals to A1..C1, lowercase to C2..DF and ` ^ _)";

fn usage() -> String {
	format!("{USAGE}\n\n{}", cli_common::COMMON_USAGE)
}

fn roundtrip(o: &jobs::Options, dir: Option<PathBuf>) -> i32 {
	let Some(dir) = dir else {
		leprintln!("не указана папка\n\n{}", "no folder given\n\n{}", usage());
		return 2;
	};
	if !dir.is_dir() {
		leprintln!("нет папки {}", "no folder {}", dir.display());
		return 2;
	}
	let mut r = cli_common::Roundtrip::default();
	for f in cli_common::walk(&dir) {
		let name = f.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
		let stem = name.split('.').next().unwrap_or("").to_string();
		let is_scena = name.ends_with(".bin") && f.parent().and_then(|p| p.file_name()).is_some_and(|p| p.to_string_lossy().to_lowercase().starts_with("scena"));
		let is_table = name.ends_with("._dt") || name.ends_with(".dt2");
		let is_font = name.ends_with(".itf");
		if !is_scena && !is_table && !is_font {
			continue;
		}
		let d = match std::fs::read(&f) {
			Ok(d) => d,
			Err(e) => {
				r.add(&f, &[], Err(e.to_string()));
				continue;
			}
		};
		let res = if is_font && d.get(..2) != Some(&[1, 1]) {
			Ok(None)
		} else if is_font {
			font::decompile(&d).and_then(|(p, j)| font::compile(&p, &j)).map(|b| {
				let glyphs = |x: &[u8]| font::read(x).ok().map(|f| f.glyphs);
				Some(if b != d && glyphs(&b) == glyphs(&d) { d.clone() } else { b })
			})
		} else if is_scena {
			scena::decompile_json(o.title, &d).and_then(|(t, _)| scena::compile_any(&t, &name).map(|(b, _)| Some(b)))
		} else if !dt::is_supported(&stem) {
			Ok(None)
		} else if o.tables_json {
			dt::decompile_json(&d, &stem, &name).and_then(|(b, _)| dt::compile_json(&b).map(Some))
		} else {
			dt::decompile_xlsx(&d, &stem, &name).and_then(|(b, _)| dt::compile_xlsx(&b).map(Some))
		};
		r.add(&f, &d, res);
	}
	r.finish()
}

fn main() {
	crossbell_tool::crash::install("CrossbellTool", env!("VER_CROSSBELLTOOL"));
	let args: Vec<String> = std::env::args().skip(1).collect();
	if args.is_empty() && (cfg!(windows) || std::env::var("KISEKI_GUI").is_ok()) {
		crossbell_gui::run();
		return;
	}
	#[cfg(windows)]
	{
		unsafe {
			windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
		}
	}
	std::process::exit(cli(args));
}

fn cli(args: Vec<String>) -> i32 {
	let Some(cmd) = args.first().cloned() else {
		println!("{}", usage());
		return 0;
	};
	let mut o = jobs::Options {
		title: Title::Zero,
		game_dir: PathBuf::new(),
		proj_dir: PathBuf::new(),
		out_dir: PathBuf::new(),
		scena: true,
		tables: true,
		textures: true,
		other: false,
		keep_failed: true,
		tex_dds: false,
		tables_json: false,
		check: true,
		mask: String::new(),
		only_changed: true,
		overwrite_edited: false,
		include: None,
		build_only: None,
	};
	let mut args = args;
	for k in 1..args.len() {
		if args[k - 1] == "--game" && matches!(args[k].to_lowercase().as_str(), "zero" | "azure" | "ao") {
			args[k - 1] = "--title".into();
		}
	}
	let a = match cli_common::parse(&args, &["--ttf", "--chars", "--codes"], &[]) {
		Ok(a) => a,
		Err(e) => {
			eprintln!("{e}\n\n{}", usage());
			return 2;
		}
	};
	let game_given = a.title.is_some();
	if let Some(t) = &a.title {
		o.title = match t.to_lowercase().as_str() {
			"zero" => Title::Zero,
			"azure" | "ao" => Title::Azure,
			g => {
				leprintln!("неизвестная игра: {g} (zero, azure)", "unknown game: {g} (zero, azure)");
				return 2;
			}
		};
	}
	o.game_dir = a.game.clone();
	o.proj_dir = a.proj.clone();
	o.out_dir = a.out.clone();
	o.mask = a.mask.clone();
	(o.scena, o.tables, o.textures, o.other) = (a.has_type("scena"), a.has_type("table"), a.has_type("texture"), a.has_type("other"));
	o.only_changed = a.changed.unwrap_or(true);
	o.keep_failed = a.keep_failed.unwrap_or(true);
	o.overwrite_edited = a.overwrite;
	o.tex_dds = a.dds;
	o.tables_json = a.tables_json;
	o.check = !a.no_check;
	if let Some(only) = &a.only.as_ref().map(|v| v.iter().map(|k| k.to_lowercase()).collect::<Vec<_>>()) {
		if cmd == "compile" { o.build_only = Some(only.clone()) } else { o.include = Some(only.clone()) }
	}
	if cmd == "decompile" && let Some(on) = a.sections {
		cli_common::apply_sections(&o.proj_dir, &jobs::SECTIONS, on);
	}
	let file = a.free.first().map(PathBuf::from);
	if !game_given
		&& let Some(g) = jobs::project_game(&o.proj_dir) {
			o.title = g;
		}
	let s = match cmd.as_str() {
		"decompile" => jobs::decompile(&o, &Console),
		"compile" => jobs::compile(&o, &Console),
		"extract" => jobs::extract(&o, &Console),
		"file" => return single_file(&o, file),
		"roundtrip" => return roundtrip(&o, file),
		"ttf" => return ttf_font(file, &a),
		_ => { println!("{}", usage()); return 2 }
	};
	if s.failed > 0 { 1 } else { 0 }
}

/// Sprite .itc -> a "name_frames" folder with PNG frames.
///
/// Спрайт .itc -> папка «имя_frames» с кадрами PNG.
fn sprite_frames(f: &std::path::Path, data: &[u8]) -> i32 {
	let dir = f.with_file_name(format!("{}_frames", f.file_stem().unwrap_or_default().to_string_lossy()));
	let r = itp::itc_decode(data).and_then(|frames| {
		std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
		frames.iter().enumerate().try_for_each(|(i, png)| std::fs::write(dir.join(format!("{i:03}.png")), png).map_err(|e| e.to_string()))
	});
	match r {
		Ok(()) => { println!("{}", dir.display()); 0 }
		Err(e) => { leprintln!("ошибка: {e}", "error: {e}"); 1 }
	}
}

/// "name_frames" folder -> "name_new.itc": everything except the changed frames comes from the game file next to it.
///
/// Папка «имя_frames» -> «имя_new.itc»: из файла игры рядом берётся всё, кроме изменённых кадров.
fn sprite_back(dir: &std::path::Path) -> i32 {
	let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
	let Some(base) = name.strip_suffix("_frames") else { leprintln!("ошибка: нужна папка <имя>_frames", "error: a <name>_frames folder is needed"); return 2 };
	let orig_path = dir.with_file_name(format!("{base}.itc"));
	let r = (|| -> Result<PathBuf, String> {
		let orig = std::fs::read(&orig_path).map_err(|e| lformat!("нужен оригинал {} рядом: {e}", "the original {} is needed next to it: {e}", orig_path.display()))?;
		let mut edited = Vec::new();
		for (i, png) in itp::itc_decode(&orig)?.into_iter().enumerate() {
			let cur = std::fs::read(dir.join(format!("{i:03}.png"))).map_err(|e| e.to_string())?;
			if cur != png {
				edited.push((i, cur));
			}
		}
		let out = dir.with_file_name(format!("{base}_new.itc"));
		std::fs::write(&out, itp::itc_replace(&orig, &edited)?).map_err(|e| e.to_string())?;
		Ok(out)
	})();
	match r {
		Ok(p) => { println!("{}", p.display()); 0 }
		Err(e) => { leprintln!("ошибка: {e}", "error: {e}"); 1 }
	}
}

fn single_file(o: &jobs::Options, file: Option<PathBuf>) -> i32 {
	let Some(f) = file else { leprintln!("не указан файл", "no file given"); return 2 };
	let name = f.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
	let stem = name.split('.').next().unwrap_or("").to_string();
	if f.is_dir() {
		return sprite_back(&f);
	}
	let data = match std::fs::read(&f) { Ok(d) => d, Err(e) => { eprintln!("{e}"); return 1 } };
	let res: Result<(PathBuf, Vec<u8>), String> = if name.ends_with(".bin") {
		scena::decompile_json(o.title, &data).map(|(t, w)| {
			if let Some(w) = w { leprintln!("предупреждение: {w}", "warning: {w}") }
			(f.with_extension("json"), t.into_bytes())
		})
	} else if name.ends_with(".itc") {
		return sprite_frames(&f, &data);
	} else if name.ends_with(".itf") {
		match font::decompile(&data) {
			Ok((png, json)) => {
				let (p, j) = (f.with_extension("png"), f.with_extension("json"));
				return match std::fs::write(&p, png).and_then(|_| std::fs::write(&j, json)) {
					Ok(()) => { println!("{}\n{}", p.display(), j.display()); 0 }
					Err(e) => { eprintln!("{e}"); 1 }
				};
			}
			Err(e) => Err(e),
		}
	} else if (name.ends_with("._dt") || name.ends_with(".dt2")) && o.tables_json {
		dt::decompile_json(&data, &stem, &name).map(|(b, _)| (f.with_file_name(format!("{stem}.json")), b))
	} else if name.ends_with("._dt") || name.ends_with(".dt2") {
		dt::decompile_xlsx(&data, &stem, &name).map(|(b, _)| (f.with_file_name(format!("{stem}.xlsx")), b))
	} else if name.ends_with(".itp") {
		itp::decompile(&data).map(|d| (f.with_extension("png"), d.png))
	} else if name.ends_with(".png") {
		itp::compile(&data, 0, None).map(|(d, _)| (f.with_extension("itp"), d))
	} else if name.ends_with(".xlsx") {
		let ext = if stem.starts_with("monsnote") { "dt2" } else { "_dt" };
		dt::compile_xlsx(&data).map(|d| (f.with_file_name(format!("{stem}.{ext}")), d))
	} else if name.ends_with(".json") || name.ends_with(".txt") {
		let src = String::from_utf8_lossy(&data).into_owned();
		if font::looks_like(&src) {
			match std::fs::read(f.with_extension("png")) {
				Ok(png) => font::compile(&png, &src).map(|d| (f.with_file_name(format!("{stem}_new.itf")), d)),
				Err(e) => Err(lformat!("нет картинки букв {stem}.png рядом: {e}", "no letter image {stem}.png next to it: {e}")),
			}
		} else if scena_json::looks_like(&src) || scena::looks_like_scena_text(&src) {
			scena::compile_any(&src, &name).map(|(d, _)| (f.with_extension("bin"), d))
		} else if dt::looks_like_table_json(&src) {
			dt::compile_json(&data).map(|d| (f.with_file_name(format!("{stem}.{}", if stem.starts_with("monsnote") { "dt2" } else { "_dt" })), d))
		} else if dt::looks_like_table_text(&src) {
			dt::compile(&src).map(|d| (f.with_file_name(format!("{stem}._dt")), d))
		} else {
			Err(tr("не похоже на файл, созданный этой программой", "does not look like a file created by this program").into())
		}
	} else {
		Err(tr("неизвестный тип файла", "unknown file type").into())
	};
	match res {
		Ok((p, d)) => {
			let built = name.ends_with(".json") || name.ends_with(".txt") || name.ends_with(".xlsx") || name.ends_with(".png");
			let p = if built && p.exists() {
				p.with_file_name(format!("{}_new.{}", p.file_stem().unwrap_or_default().to_string_lossy(), p.extension().unwrap_or_default().to_string_lossy()))
			} else {
				p
			};
			match std::fs::write(&p, d) {
			Ok(()) => { println!("{}", p.display()); 0 }
			Err(e) => { eprintln!("{e}"); 1 }
			}
		}
		Err(e) => { leprintln!("ошибка: {e}", "error: {e}"); 1 }
	}
}

fn ttf_font(file: Option<PathBuf>, a: &cli_common::Args) -> i32 {
	let (Some(f), Some(ttf)) = (file, a.extra_val("--ttf")) else {
		leprintln!("нужны шрифт игры (font.itf или font.json) и --ttf <файл>\n\n{}", "the game font (font.itf or font.json) and --ttf <file> are needed\n\n{}", usage());
		return 2;
	};
	let codes = match a.extra_val("--codes").unwrap_or("unicode").to_lowercase().as_str() {
		"unicode" => font::Codes::Unicode,
		"sjis-ru" | "sjis" => font::Codes::SjisRu,
		c => {
			leprintln!("неизвестное --codes {c} (unicode, sjis-ru)", "unknown --codes {c} (unicode, sjis-ru)");
			return 2;
		}
	};
	match font::ttf_files(&f, std::path::Path::new(ttf), a.extra_val("--chars").unwrap_or("ru"), codes) {
		Ok((out, n)) => {
			lprintln!("букв из .ttf: {n} -> {} (+ .png, .json)", "letters from .ttf: {n} -> {} (+ .png, .json)", out.display());
			0
		}
		Err(e) => {
			eprintln!("{}: {e}", f.display());
			1
		}
	}
}
