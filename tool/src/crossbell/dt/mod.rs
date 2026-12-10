//! ._dt tables of Trails from Zero / Trails to Azure: the general model (model), the layouts of specific tables (formats), Excel (xlsx).
//!
//! Таблицы ._dt Trails from Zero / Trails to Azure: общая модель (model), разметка конкретных таблиц (formats), Excel (xlsx).

#[allow(unused_imports)]
use crate::{leprintln, lformat, lprintln};
#[allow(unused_imports)]
use crate::lang::tr;
pub mod model;
pub mod formats;
pub mod xlsx;

use model::{Disc, Doc};

pub const MAGIC: &str = "; kiseki-tool table";

pub fn is_supported(stem: &str) -> bool {
	formats::find(stem).is_some()
}

/// ._dt -> text. Includes a check: the text is built back and compared with the source.
///
/// ._dt -> текст. Внутри делается проверка: текст собирается обратно и сравнивается с исходником.
pub fn decompile(data: &[u8], stem: &str, file_name: &str) -> Result<(String, usize), String> {
	let fmt = formats::find(stem).ok_or_else(|| tr("формат этой таблицы пока не поддерживается", "this table's format is not supported yet").to_string())?;
	let mut d = Disc::new(data);
	(fmt.rule)(&mut d)?;
	let doc = d.finish()?;
	let header = lformat!("{MAGIC} | файл: {file_name} | формат: {}\n\
		 ; Редактируйте текст под строками вида «@@ s12». Перевод строки в тексте = перевод строки в игре.\n\
		 ; {{xNN}} — служебный байт (цвет, пауза и т.п.), {{{{ — символ «{{».\n\
		 ; Строки «@@@ dN: ...» — служебные данные с указателями, их лучше не трогать.\n\
		 ; Метки (s12, d3) и их порядок менять нельзя.\n\n", "{MAGIC} | file: {file_name} | format: {}\n; Edit the text under lines like '@@ s12'. A line break in the text is a line break in the game.\n; {{xNN}} is a service byte (color, pause and so on), {{{{ is the '{{' character.\n; Lines '@@@ dN: ...' are service data with pointers, better leave them alone.\n; Labels (s12, d3) and their order must not change.\n\n",
		fmt.name
	);
	let text = doc.to_text(&header);
	let back = Doc::from_text(&text).map_err(|e| lformat!("внутренняя ошибка проверки: {e}", "internal check error: {e}"))?;
	let bin = back.build().map_err(|e| lformat!("внутренняя ошибка проверки: {e}", "internal check error: {e}"))?;
	if bin != data {
		return Err(tr("внутренняя ошибка: после обратной сборки файл отличается от исходного", "internal error: after building back the file differs from the source").into());
	}
	Ok((text, doc.string_count()))
}

pub fn compile(src: &str) -> Result<Vec<u8>, String> {
	let src = crate::crossbell::text::normalize(src);
	let doc = Doc::from_text(&src)?;
	doc.build()
}

pub fn looks_like_table_text(src: &str) -> bool {
	src.trim_start_matches('\u{FEFF}').starts_with(MAGIC)
}

/// ._dt -> Excel workbook. Checks that the workbook builds back into the same file.
///
/// ._dt -> книга Excel. Проверяет, что книга собирается обратно в тот же файл.
pub fn decompile_xlsx(data: &[u8], stem: &str, file_name: &str) -> Result<(Vec<u8>, usize), String> {
	let fmt = formats::find(stem).ok_or_else(|| tr("формат этой таблицы пока не поддерживается", "this table's format is not supported yet").to_string())?;
	let mut d = Disc::new(data);
	(fmt.rule)(&mut d)?;
	let doc = d.finish()?;
	let book = xlsx::write(&doc, file_name, fmt.name)?;
	let back = compile_xlsx(&book).map_err(|e| lformat!("внутренняя ошибка проверки: {e}", "internal check error: {e}"))?;
	if back != data {
		return Err(tr("внутренняя ошибка: после обратной сборки файл отличается от исходного", "internal error: after building back the file differs from the source").into());
	}
	Ok((book, doc.string_count()))
}

pub fn decompile_json(data: &[u8], stem: &str, file_name: &str) -> Result<(Vec<u8>, usize), String> {
	let fmt = formats::find(stem).ok_or_else(|| tr("формат этой таблицы пока не поддерживается", "this table's format is not supported yet").to_string())?;
	let mut d = Disc::new(data);
	(fmt.rule)(&mut d)?;
	let doc = d.finish()?;
	let recs: Vec<serde_json::Value> = (0..doc.items.len())
		.map(|i| match doc.item_text(i) {
			Some(t) => serde_json::json!({ "Код": doc.item_header(i), "Text": t }),
			None => serde_json::json!({ "Код": doc.item_header(i) }),
		})
		.collect();
	let v = serde_json::json!({ "Таблица": file_name, "Формат": fmt.name, "Записи": recs });
	let json = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
	let back = compile_json(&json).map_err(|e| lformat!("внутренняя ошибка проверки: {e}", "internal check error: {e}"))?;
	if back != data {
		return Err(tr("внутренняя ошибка: после обратной сборки файл отличается от исходного", "internal error: after building back the file differs from the source").into());
	}
	Ok((json, doc.string_count()))
}

pub fn compile_json(json: &[u8]) -> Result<Vec<u8>, String> {
	let v: serde_json::Value = serde_json::from_slice(json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(json)).map_err(|e| lformat!("ошибка JSON: {e}", "JSON error: {e}"))?;
	let recs = v.get("Записи").and_then(|r| r.as_array()).ok_or(tr("нет «Записи» — это не таблица этой программы", "no records key: this is not a table of this program"))?;
	let mut s = String::from("; kiseki-tool table (из JSON)\n\n");
	for (n, r) in recs.iter().enumerate() {
		let code = r.get("Код").and_then(|c| c.as_str()).ok_or_else(|| lformat!("запись {n}: нет «Код»", "record {n}: no code key"))?;
		s.push_str(code);
		s.push('\n');
		if let Some(t) = r.get("Text").and_then(|t| t.as_str()) {
			let t = crate::crossbell::text::normalize(t);
			model::push_text_lines(&mut s, &t);
		}
	}
	Doc::from_text(&s)?.build()
}

pub fn looks_like_table_json(src: &str) -> bool {
	let t = src.trim_start_matches('\u{FEFF}').trim_start();
	t.starts_with('{') && t.contains("\"Таблица\"") && t.contains("\"Записи\"")
}

pub fn compile_xlsx(book: &[u8]) -> Result<Vec<u8>, String> {
	let text = xlsx::to_table_text(book)?;
	let doc = Doc::from_text(&text)?;
	doc.build()
}

/// Excel workbook -> ._dt with protection against accidental edits of service data: service names (file and model
/// names, without spaces or Russian letters) are taken from the original `orig`. Numbers and other data are not touched,
/// as they may be changed on purpose. Ok: (the file, what was restored from the original). If the original can't be read
/// or is laid out differently, the workbook is built as it is.
///
/// Книга Excel -> ._dt с защитой от случайной правки служебного: служебные имена
/// (имена файлов, моделей — без пробелов и русских букв) берутся из оригинала `orig`. Числа и другие
/// данные не трогаются — их могут менять намеренно.
/// Ok: (файл, что возвращено как в оригинале). Если оригинал не читается или устроен иначе — сборка как есть.
pub fn compile_xlsx_checked(book: &[u8], orig: &[u8], stem: &str) -> Result<(Vec<u8>, Vec<String>), String> {
	use model::Item;
	let text = xlsx::to_table_text(book)?;
	let mut doc = Doc::from_text(&text)?;
	let od = formats::find(stem).and_then(|fmt| {
		let mut d = Disc::new(orig);
		(fmt.rule)(&mut d).ok()?;
		d.finish().ok()
	});
	let mut fixed = Vec::new();
	if let Some(od) = od.filter(|od| od.items.len() == doc.items.len()) {
		for i in 0..od.items.len() {
			let restore = match (&od.items[i], &doc.items[i]) {
				(Item::Str { .. }, Item::Str { .. }) => {
					let ot = od.item_text(i).unwrap_or_default();
					let r = crate::crossbell::compare::identifier(ot.trim()) && doc.item_text(i).as_deref() != Some(ot.as_str());
					if r {
						fixed.push(format!("«{}» (s{i})", ot.trim()));
					}
					r
				}
				_ => false,
			};
			if restore {
				doc.items[i] = od.items[i].clone();
			}
		}
	}
	Ok((doc.build()?, fixed))
}

/// Table strings: (ID "sN", matching key, text). The key is which data block and which field in it points to the
/// string ("d12.3"), so the strings of the original and translated tables match even if the translator moved them around.
///
/// Строки таблицы: (ID «sN», ключ для сверки, текст).
/// Ключ — какой блок данных и какое поле в нём указывает на строку («d12.3»): так строки
/// английской и русской таблицы совпадают, даже если переводчик переложил строки в файле иначе.
fn keyed(doc: &Doc) -> Vec<(String, String, String)> {
	use model::{Item, Tok};
	let mut refkey: Vec<Option<String>> = vec![None; doc.items.len()];
	let mut di = 0usize;
	for it in &doc.items {
		if let Item::Data(toks) = it {
			let mut pi = 0usize;
			for t in toks {
				if let Tok::Ptr { target, .. } = t {
					if let Some(slot) = refkey.get_mut(*target)
						&& slot.is_none() {
							*slot = Some(format!("d{di}.{pi}"));
						}
					pi += 1;
				}
			}
			di += 1;
		}
	}
	let mut out = Vec::new();
	let mut k = 0usize;
	for (i, rk) in refkey.iter().enumerate() {
		if let Some(t) = doc.item_text(i) {
			let key = rk.clone().unwrap_or_else(|| format!("#{k}"));
			out.push((format!("s{i}"), key, t));
			k += 1;
		}
	}
	out
}

/// Strings of a ._dt table.
///
/// Строки таблицы ._dt.
pub fn texts(data: &[u8], stem: &str) -> Result<Vec<(String, String, String)>, String> {
	let fmt = formats::find(stem).ok_or_else(|| tr("формат этой таблицы пока не поддерживается", "this table's format is not supported yet").to_string())?;
	let mut d = Disc::new(data);
	(fmt.rule)(&mut d)?;
	let doc = d.finish()?;
	Ok(keyed(&doc))
}

/// Strings of an Excel workbook made by CrossbellTool.
///
/// Строки книги Excel, сделанной CrossbellTool.
pub fn texts_xlsx(book: &[u8]) -> Result<Vec<(String, String, String)>, String> {
	let text = xlsx::to_table_text(book)?;
	let doc = Doc::from_text(&text)?;
	Ok(keyed(&doc))
}
