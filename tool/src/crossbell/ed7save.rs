//! Saves of Trails from Zero / Trails to Azure (PC): "Saved Games\Falcom\Zero|Ao\dataNNNN\savedata.dat", zstd,
//! inside data of a fixed size (Zero 155,624 bytes, Azure 156,732). At the end two sums: the sum of all u32 before them and
//! -(sum + the number of those u32). The layout was checked on all Zero and Azure slots (play time and party against info.txt).
//!
//! The game's tables (t_item, t_ittxt, t_name, t_magic, t_quartz) come from data.dat next to the program: "<Zero|Azure>/<file>".
//!
//! Сохранения Trails from Zero / Trails to Azure (PC): «Saved Games\Falcom\Zero|Ao\dataNNNN\savedata.dat» — zstd,
//! внутри данные постоянного размера (Zero 155 624 байта, Azure 156 732). В конце две суммы: сумма всех u32 до них и
//! −(сумма + число этих u32). Раскладка сверена по всем слотам Zero и Azure (время игры и отряд — с info.txt).
//!
//! Таблицы игры (t_item, t_ittxt, t_name, t_magic, t_quartz) — из data.dat рядом с программой: «<Zero|Azure>/<файл>».

#[allow(unused_imports)]
use crate::{leprintln, lformat, lprintln};
#[allow(unused_imports)]
use crate::lang::tr;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

/// Addresses of one game.
///
/// Адреса одной игры.
pub struct Profile {
	pub name: &'static str,
	/// folder in data.dat
	///
	/// папка в data.dat
	pub dir: &'static str,
	/// folder in "Saved Games\Falcom"
	///
	/// папка в «Saved Games\Falcom»
	pub falcom: &'static str,
	pub size: usize,
	/// character records of 52 bytes: HP max, HP (u32), level, EP max, EP, CP (u16), EXP (u32), STR...SPD (u16),
	/// two more numbers and CP max (u16)
	///
	/// записи персонажей по 52 байта: HP max, HP (u32), уровень, EP max, EP, CP (u16), опыт (u32), STR…SPD (u16),
	/// ещё два числа и CP max (u16)
	pub chr: usize,
	/// equipment, 5 u16 each: weapon, armour, shoes, two accessories
	///
	/// снаряжение по 5 u16: оружие, броня, обувь, два аксессуара
	pub equip: usize,
	/// crafts: craft_n u16 per character (normal and combination ones), followed by S-crafts, 5 u16 each
	///
	/// крафты: craft_n u16 на персонажа (обычные и совместные), за ними S-крафты по 5 u16
	pub crafts: usize,
	pub craft_n: usize,
	pub scrafts: usize,
	/// orbment: 7 x (u16 quartz, u16 slot level: 0 = locked); in Azure slot 0 is the master quartz
	///
	/// орбмент: 7 × (u16 кварц, u16 уровень ячейки: 0 — закрыта); у Azure ячейка 0 — мастер-кварц
	pub orb: usize,
	/// inventory: (u16 number, u16 count) in a row, in the order obtained; ends with number 0
	///
	/// инвентарь: (u16 номер, u16 количество) подряд, в порядке получения; конец — номер 0
	pub items: usize,
	pub mira: usize,
	/// 7 x u32: Earth, Water, Fire, Wind, Time, Space, Mirage
	///
	/// 7 × u32: Earth, Water, Fire, Wind, Time, Space, Mirage
	pub sepith: usize,
	/// play time, seconds (u32)
	///
	/// время игры, секунды (u32)
	pub time: usize,
	/// party: 8 x u16 t_name numbers (0xFF = empty); the first 4 are in battle
	///
	/// отряд: 8 × u16 номеров t_name (0xFF — пусто); первые 4 — в бою
	pub party: usize,
	/// character record -> t_name number (12 x u16): in Azure, records 4 and 5 are Wazy (31) and Rixia (32)
	///
	/// запись персонажа → номер t_name (12 × u16): у Azure в записях 4 и 5 — Wazy (31) и Rixia (32)
	pub chr_names: usize,
	/// difficulty (byte): 0 Normal, 1 Hard, 2 Nightmare, 3 Easy
	///
	/// сложность (байт): 0 Normal, 1 Hard, 2 Nightmare, 3 Easy
	pub difficulty: usize,
	pub master_quartz: bool,
	/// records the player controls (the others are empty)
	///
	/// записи, которыми управляет игрок (остальные пустые)
	pub playable: &'static [usize],
	/// level limit
	///
	/// предел уровня
	pub max_level: u32,
	/// DP, detective points (u32; Zero data0114: 324, as in the Detective Notebook)
	///
	/// DP — очки детектива (u32; Zero data0114: 324, как в Detective Notebook)
	pub dp: usize,
	/// detective ranks: (name, from which DP); empty = no table
	///
	/// ранги детектива: (название, с какого DP); пусто — таблицы нет
	pub ranks: &'static [(&'static str, u32)],
	/// reward for each rank (item number, 0 = none): a table in zero.exe / ao.exe
	///
	/// награда за каждый ранг (номер предмета, 0 — нет): таблица в zero.exe / ao.exe
	pub rank_rewards: [u32; 15],
	/// Combat Notebook: battle counters u16 (see BATTLE_STATS); checked against screenshots of Zero (data0114) and Azure (data0150)
	///
	/// Combat Notebook — счётчики боёв u16 (см. BATTLE_STATS); сверено со скриншотами Zero (data0114) и Azure (data0150)
	pub battle: usize,
	/// casino tokens (Tokens), u32: matched in data0007/0126-0128 (Zero) and data0051/0155-0157 (Azure)
	///
	/// жетоны казино (Tokens), u32 — совпало в data0007/0126–0128 (Zero) и data0051/0155–0157 (Azure)
	pub tokens: usize,
	/// female characters (t_name numbers): they cannot wear male clothes and vice versa
	///
	/// женские персонажи (номера t_name): им нельзя мужскую одежду и наоборот
	pub female: &'static [u32],
}

pub const CHARS: usize = 12;
pub const RECORD: usize = 52;
pub const PARTY: usize = 8;
pub const PARTY_ACTIVE: usize = 4;
/// how many inventory entries the program is ready to use (the save has room for many more, and the game has fewer than 800 different items)
///
/// столько записей инвентаря программа готова занять (место в сохранении есть на много больше, а разных предметов
/// в игре меньше 800)
pub const ITEMS_CAP: usize = 1000;

pub static ZERO: Profile = Profile {
	name: "Trails from Zero",
	dir: "Zero",
	falcom: "Zero",
	size: 155_624,
	chr: 0x98,
	equip: 0x308,
	crafts: 0xB00,
	craft_n: 10,
	scrafts: 0xBF0,
	orb: 0xC68,
	items: 0xDB8,
	mira: 0x19BB8,
	sepith: 0x19BC8,
	time: 0x19C10,
	party: 0x1AC04,
	chr_names: 0x1AF7C,
	difficulty: 0x1EF91,
	master_quartz: false,
	playable: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
	max_level: 50,
	dp: 0x19BA8,
	battle: 0x1EF9C,
	tokens: 0x19BC0,
	ranks: &[
		("15th Class", 0),
		("14th Class", 16),
		("13th Class", 41),
		("12th Class", 56),
		("11th Class", 70),
		("10th Class", 89),
		("9th Class", 110),
		("8th Class", 130),
		("7th Class", 150),
		("6th Class", 197),
		("5th Class", 224),
		("4th Class", 269),
		("3rd Class", 294),
		("2nd Class", 324),
		("1st Class", 376),
	],
	rank_rewards: [0, 76, 172, 77, 145, 79, 153, 78, 146, 80, 81, 152, 1615, 1515, 176],
	female: &[1, 2, 5, 6, 8],
};

pub static AZURE: Profile = Profile {
	name: "Trails to Azure",
	dir: "Azure",
	falcom: "Ao",
	size: 156_732,
	chr: 0x94,
	equip: 0x304,
	crafts: 0xAFC,
	craft_n: 15,
	scrafts: 0xC64,
	orb: 0xCDC,
	items: 0xE2C,
	mira: 0x19C2C,
	sepith: 0x19C3C,
	time: 0x19C84,
	party: 0x1AFE0,
	chr_names: 0x1B358,
	difficulty: 0x1F36D,
	master_quartz: true,
	playable: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
	max_level: 150,
	dp: 0x19C1C,
	battle: 0x1F378,
	tokens: 0x19C34,
	ranks: &[
		("15th Class", 0),
		("14th Class", 15),
		("13th Class", 35),
		("12th Class", 55),
		("11th Class", 75),
		("10th Class", 95),
		("9th Class", 120),
		("8th Class", 145),
		("7th Class", 170),
		("6th Class", 200),
		("5th Class", 230),
		("4th Class", 260),
		("3rd Class", 290),
		("2nd Class", 330),
		("1st Class", 380),
	],
	rank_rewards: [0, 76, 186, 77, 228, 52, 176, 78, 173, 53, 81, 1626, 1532, 237, 54],
	female: &[1, 2, 5, 32, 8],
};

/// Combat Notebook in the order of the game's screen: (name, u16 offset from Profile::battle). +6 is unknown (0).
///
/// Combat Notebook в порядке экрана игры: (название, смещение u16 от Profile::battle). +6 — неизвестно (0).
pub const BATTLE_STATS: [(&str, usize); 10] = [
	("Total Battles Fought", 0),
	("Victories", 4),
	("Character K.O.s Suffered", 2),
	("Times Escaped", 8),
	("Enemies Slain", 20),
	("S-Breaks Used", 12),
	("Support Crafts Used", 14),
	("Party Advantages Gained", 16),
	("Enemy Advantages Suffered", 18),
	("Battles Retried", 10),
];

/// Difficulty: (value in the save, name) in the order of the game's menu.
///
/// Сложность: (значение в сохранении, название) в порядке меню игры.
pub const DIFFICULTY: [(u8, &str); 4] = [(3, "Easy"), (0, "Normal"), (1, "Hard"), (2, "Nightmare")];

/// Unpack savedata.dat (Zero or Azure data).
///
/// Распаковать savedata.dat (данные Zero или Azure).
pub fn read(path: &Path) -> Result<Vec<u8>, String> {
	let raw = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
	if raw.len() < 8 || raw[..4] != [0x28, 0xB5, 0x2F, 0xFD] {
		return Err(lformat!("{}: это не сохранение Zero / Azure (нет сжатия zstd)", "{}: not a Zero / Azure save (no zstd compression)", path.display()));
	}
	let mut dec = ruzstd::decoding::StreamingDecoder::new(&raw[..]).map_err(|e| format!("{}: {e}", path.display()))?;
	let mut d = Vec::new();
	dec.read_to_end(&mut d).map_err(|e| format!("{}: {e}", path.display()))?;
	if d.len() != ZERO.size && d.len() != AZURE.size {
		return Err(lformat!("{}: размер данных {} — это не сохранение Trails from Zero / Trails to Azure", "{}: data size {} — not a Trails from Zero / Trails to Azure save", path.display(), d.len()));
	}
	Ok(d)
}

/// Unpack and check that this is a save of the right game.
///
/// Распаковать и проверить, что это сохранение нужной игры.
pub fn read_for(g: &Profile, path: &Path) -> Result<Vec<u8>, String> {
	let d = read(path)?;
	if d.len() != g.size {
		let other = if d.len() == ZERO.size { ZERO.name } else { AZURE.name };
		return Err(lformat!("{}: это сохранение {other}", "{}: this save is from {other}", path.display()));
	}
	Ok(d)
}

/// Sums at the end of the data: (sum of u32, -(sum + number of u32)).
///
/// Суммы в конце данных: (сумма u32, −(сумма + число u32)).
pub fn sums(d: &[u8]) -> (u32, u32) {
	let n = (d.len() - 8) / 4;
	let s = d[..n * 4].chunks_exact(4).fold(0u32, |a, w| a.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]])));
	(s, 0u32.wrapping_sub(s.wrapping_add(n as u32)))
}

pub fn sums_ok(d: &[u8]) -> bool {
	let (a, b) = sums(d);
	u32_at(d, d.len() - 8) == a && u32_at(d, d.len() - 4) == b
}

pub fn fix_sums(d: &mut [u8]) {
	let (a, b) = sums(d);
	let n = d.len();
	set_u32(d, n - 8, a);
	set_u32(d, n - 4, b);
}

/// Recalculate the sums, compress the way the game expects and write (through a temporary file, with a check).
///
/// Пересчитать суммы, сжать, как ждёт игра, и записать (через временный файл, с проверкой).
pub fn write(path: &Path, d: &mut [u8]) -> Result<(), String> {
	fix_sums(d);
	let out = crate::crossbell::save::pack(d);
	let tmp = path.with_extension("tmp");
	std::fs::write(&tmp, &out).map_err(|e| format!("{}: {e}", tmp.display()))?;
	let back = read(&tmp)?;
	if back != d {
		let _ = std::fs::remove_file(&tmp);
		return Err(tr("проверка записи не прошла: файл распаковывается не в то же самое", "write check failed: the file does not unpack to the same data").into());
	}
	std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The detective rank the game shows: a u32 right after DP and 4 more bytes (DP + 8), an index in `ranks` (0 = 15th Class).
/// Found on 135 Zero saves and 147 Azure saves: it matches the rank by DP, except for a save made exactly at a threshold, where
/// the game has not recalculated yet. When the editor changes DP, it sets the rank too.
///
/// Ранг детектива, который показывает игра: u32 сразу после DP и ещё 4 байт (DP + 8), номер в `ranks` (0 — 15th Class).
/// Найдено по 135 сохранениям Zero и 147 Azure: совпадает с рангом по DP, кроме сохранения ровно на
/// пороге, где игра ещё не пересчитала. Редактор меняет DP — ставит и ранг.
pub fn rank_of_dp(g: &Profile, dp: u32) -> u32 {
	g.ranks.iter().rposition(|&(_, t)| dp >= t).unwrap_or(0) as u32
}

pub fn set_dp(g: &Profile, d: &mut [u8], dp: u32) {
	set_u32(d, g.dp, dp);
	if !g.ranks.is_empty() {
		set_u32(d, g.dp + 8, rank_of_dp(g, dp));
	}
}

pub fn u32_at(d: &[u8], o: usize) -> u32 {
	u32::from_le_bytes(d[o..o + 4].try_into().unwrap())
}
pub fn set_u32(d: &mut [u8], o: usize, v: u32) {
	d[o..o + 4].copy_from_slice(&v.to_le_bytes());
}
pub fn u16_at(d: &[u8], o: usize) -> u32 {
	u16::from_le_bytes([d[o], d[o + 1]]) as u32
}
pub fn set_u16(d: &mut [u8], o: usize, v: u32) {
	d[o..o + 2].copy_from_slice(&(v.min(0xFFFF) as u16).to_le_bytes());
}

pub fn chr_at(g: &Profile, k: usize) -> usize {
	g.chr + k * RECORD
}

/// Fields of a character record: (offset, width 2/4).
///
/// Поля записи персонажа: (смещение, ширина 2/4).
pub mod field {
	pub const HP_MAX: usize = 0;
	pub const HP: usize = 4;
	pub const LEVEL: usize = 8;
	pub const EP_MAX: usize = 10;
	pub const EP: usize = 12;
	pub const CP: usize = 14;
	pub const EXP: usize = 16;
	/// STR, DEF, ATS, ADF, DEX, AGL, MOV, SPD: u16 in a row
	///
	/// STR, DEF, ATS, ADF, DEX, AGL, MOV, SPD — u16 подряд
	pub const STATS: usize = 20;
	pub const CP_MAX: usize = 40;
}
pub const STATS: [&str; 8] = ["STR", "DEF", "ATS", "ADF", "DEX", "AGL", "MOV", "SPD"];

/// t_name number of the character in record k.
///
/// Номер t_name персонажа записи k.
pub fn record_name(g: &Profile, d: &[u8], k: usize) -> u32 {
	u16_at(d, g.chr_names + k * 2)
}

pub fn equip_at(g: &Profile, k: usize, slot: usize) -> usize {
	g.equip + k * 10 + slot * 2
}

/// Orbment slot: (quartz, slot level).
///
/// Ячейка орбмента: (кварц, уровень ячейки).
pub fn orb_at(g: &Profile, k: usize, slot: usize) -> usize {
	g.orb + k * 28 + slot * 4
}

pub fn crafts(g: &Profile, d: &[u8], k: usize) -> Vec<u32> {
	(0..g.craft_n).map(|i| u16_at(d, g.crafts + (k * g.craft_n + i) * 2)).filter(|&c| c != 0 && c != 0xFFFF).collect()
}
pub fn scrafts(g: &Profile, d: &[u8], k: usize) -> Vec<u32> {
	(0..5).map(|i| u16_at(d, g.scrafts + (k * 5 + i) * 2)).filter(|&c| c != 0 && c != 0xFFFF).collect()
}

pub fn party(g: &Profile, d: &[u8]) -> Vec<u32> {
	(0..PARTY).map(|i| u16_at(d, g.party + i * 2)).filter(|&c| c != 0xFF && c != 0xFFFF).collect()
}
pub fn set_party(g: &Profile, d: &mut [u8], list: &[u32]) {
	for i in 0..PARTY {
		set_u16(d, g.party + i * 2, list.get(i).copied().unwrap_or(0xFF));
	}
}

pub fn difficulty(g: &Profile, d: &[u8]) -> u8 {
	d[g.difficulty]
}
pub fn set_difficulty(g: &Profile, d: &mut [u8], v: u8) {
	d[g.difficulty] = v;
}

fn item_slots(g: &Profile, d: &[u8]) -> usize {
	(0..ITEMS_CAP).take_while(|&i| u16_at(d, g.items + i * 4) != 0).count()
}

pub fn item_count(g: &Profile, d: &[u8], id: u32) -> u32 {
	(0..item_slots(g, d)).find(|&i| u16_at(d, g.items + i * 4) == id).map_or(0, |i| u16_at(d, g.items + i * 4 + 2))
}

/// Item count: 0 removes the entry (the rest move up, as in the game); a new item goes to the end of the list.
///
/// Количество предмета: 0 — запись убирается (остальные сдвигаются, как в игре), нового — в конец списка.
pub fn set_item_count(g: &Profile, d: &mut [u8], id: u32, n: u32) {
	if id == 0 {
		return;
	}
	let used = item_slots(g, d);
	let at = |i: usize| g.items + i * 4;
	match (0..used).find(|&i| u16_at(d, at(i)) == id) {
		Some(i) if n == 0 => {
			d.copy_within(at(i + 1)..at(used), at(i));
			set_u32(d, at(used - 1), 0);
		}
		Some(i) => set_u16(d, at(i) + 2, n),
		None if n > 0 && used < ITEMS_CAP => {
			set_u16(d, at(used), id);
			set_u16(d, at(used) + 2, n);
		}
		None => {}
	}
}

fn rd16(b: &[u8], o: usize) -> usize {
	b.get(o..o + 2).map_or(0, |x| u16::from_le_bytes([x[0], x[1]]) as usize)
}

fn cstr(b: &[u8], o: usize) -> String {
	let Some(s) = b.get(o..) else { return String::new() };
	let e = s.iter().position(|&c| c == 0).unwrap_or(s.len());
	cp932::decode_lossy(&s[..e])
}

/// Table with groups: the group offsets (u16) at the start, each group has its record offsets (u16); the records come after the tables.
///
/// Таблица с группами: в начале смещения групп (u16), у каждой — смещения записей (u16); записи — за таблицами.
fn grouped(b: &[u8]) -> Vec<usize> {
	let first = rd16(b, 0);
	if first < 2 {
		return Vec::new();
	}
	let starts: Vec<usize> = (0..first / 2).map(|g| rd16(b, g * 2)).collect();
	let Some(end) = starts.iter().map(|&a| rd16(b, a)).filter(|&r| r >= first).min() else { return Vec::new() };
	let mut recs = Vec::new();
	for (g, &s) in starts.iter().enumerate() {
		let e = starts.get(g + 1).copied().unwrap_or(end).min(end);
		recs.extend((s..e).step_by(2).map(|o| rd16(b, o)).filter(|&r| r >= end && r < b.len()));
	}
	recs
}

#[derive(Clone, Debug)]
pub struct Item {
	pub id: u32,
	pub name: String,
	pub desc: String,
	/// c_icon1 cell (it is also the item kind: 1-10 weapons, 11 armour, 12 shoes, 13 accessory, 18 quartz, 26 master quartz...)
	///
	/// ячейка c_icon1 (она же вид предмета: 1–10 оружие, 11 броня, 12 обувь, 13 аксессуар, 18 кварц, 26 мастер-кварц…)
	pub cell: u32,
	/// who can wear it: 0 everyone, N the character N-1, 12 men, 13 women
	///
	/// кому можно надеть: 0 — всем, N — персонажу N−1, 12 — мужчинам, 13 — женщинам
	pub owner: u8,
	pub max: u32,
	/// STR, DEF, ATS, ADF (for consumables the first one is how much it heals)
	///
	/// STR, DEF, ATS, ADF (у расходников первое — сколько лечит)
	pub stats: [i16; 4],
	/// DEX, AGL, MOV, SPD
	///
	/// DEX, AGL, MOV, SPD
	pub sub: [i8; 4],
	/// quartz rank (1, 2): it needs the same slot level
	///
	/// ранг кварца (1, 2) — нужен такой же уровень ячейки
	pub rank: u8,
	pub price: u32,
	/// quartz element 1-7 (Earth ... Mirage), 0 = none
	///
	/// стихия кварца 1–7 (Earth … Mirage), 0 — нет
	pub element: u8,
	/// element values of quartz (Earth ... Mirage), like "Element Value" in the game's menu; zeros for everything else
	///
	/// значения стихий кварца (Earth … Mirage), как «Element Value» в меню игры; у остального — нули
	pub values: [u8; 7],
}

/// Inventory tabs as in the game's Items menu (Zero): name and the cells (item kinds) in it.
///
/// Вкладки инвентаря — как в меню Items игры (Zero): название и ячейки (виды предметов) в ней.
pub const TABS: [(&str, &[u32]); 7] = [
	("Tools", &[14, 19, 22]),
	("Equip", &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]),
	("Quartz", &[18, 26]),
	("Event", &[16, 17]),
	("Ingred.", &[20]),
	("Books", &[21]),
	("Fishing", &[23, 24, 25]),
];

impl Item {
	/// Test quartz ("100% Poison" ...) and "Monster Only": they alone have no element values at all (12 in Zero, 10 in Azure).
	///
	/// Тестовые кварцы («100％ Poison» …) и «Monster Only»: у них одних нет ни одного значения стихий (12 в Zero, 10 в Azure).
	pub fn service(&self) -> bool {
		self.cell == 18 && self.values.iter().all(|&v| v == 0)
	}
}

pub fn tab_of(it: &Item) -> Option<usize> {
	TABS.iter().position(|t| t.1.contains(&it.cell))
}

pub const CELL_SEPITH: u32 = 105;
pub const CELL_QUARTZ: u32 = 89;
pub const CELL_MASTER: u32 = 73;

/// The game's items: t_item + t_item2 (stats) and t_ittxt + t_ittxt2 (names), elements from t_quartz.
///
/// Предметы игры: t_item + t_item2 (характеристики) и t_ittxt + t_ittxt2 (названия), стихии — из t_quartz.
pub fn items(item: &[&[u8]], text: &[&[u8]], quartz: &[u8], azure: bool) -> Vec<Item> {
	let mut names: HashMap<u32, (String, String)> = HashMap::new();
	for b in text {
		for r in grouped(b) {
			names.entry(rd16(b, r) as u32).or_insert_with(|| {
				let t = |o: usize| cstr(b, o).replace('㍉', "è").replace('㈱', "♥");
				(t(rd16(b, r + 4)), t(rd16(b, r + 6)))
			});
		}
	}
	let mut elem: HashMap<u32, u8> = HashMap::new();
	let mut vals: HashMap<u32, [u8; 7]> = HashMap::new();
	let (start, end) = if azure { (2, rd16(quartz, 0)) } else { (0, quartz.len()) };
	for o in (start..end.min(quartz.len())).step_by(28).take_while(|o| o + 28 <= end) {
		elem.insert(rd16(quartz, o) as u32 + 100, rd16(quartz, o + 2) as u8);
		let mut v = [0u8; 7];
		v.copy_from_slice(&quartz[o + 21..o + 28]);
		vals.insert(rd16(quartz, o) as u32 + 100, v);
	}
	let mut master: HashMap<u32, u8> = HashMap::new();
	if azure {
		for o in (end..quartz.len()).step_by(44).take_while(|o| o + 44 <= quartz.len()) {
			master.insert(rd16(quartz, o) as u32, rd16(quartz, o + 2) as u8);
		}
	}
	let mut out: Vec<Item> = Vec::new();
	let mut seen = std::collections::HashSet::new();
	for b in item {
		for r in grouped(b) {
			let Some(x) = b.get(r..r + 28) else { continue };
			let id = u16::from_le_bytes([x[0], x[1]]) as u32;
			if id == 0 || id >= 9999 || !seen.insert(id) {
				continue;
			}
			let Some((name, desc)) = names.get(&id).cloned() else { continue };
			let name = name.trim().to_string();
			if name.is_empty() || name.chars().all(|c| c == '-') {
				continue;
			}
			let cell = x[5] as u32;
			let element = if cell == 26 { master.get(&id).copied().unwrap_or(0) } else if cell == 18 { elem.get(&id).copied().unwrap_or(0) } else { 0 };
			let i16at = |o: usize| i16::from_le_bytes([x[o], x[o + 1]]);
			out.push(Item {
				id,
				name,
				desc,
				cell,
				owner: x[3],
				max: if x[4] == 0 { 99 } else { x[4] as u32 },
				stats: [i16at(12), i16at(14), i16at(16), i16at(18)],
				sub: [x[20] as i8, x[21] as i8, x[22] as i8, x[23] as i8],
				rank: x[9],
				price: u32::from_le_bytes([x[24], x[25], x[26], x[27]]),
				element,
				values: if cell == 18 { vals.get(&id).copied().unwrap_or_default() } else { [0; 7] },
			});
		}
	}
	out
}

impl Item {
	/// Icon: for quartz the cell in t_item is empty, so it is the square element stone; for master quartz, the round one.
	///
	/// Значок: у кварца в t_item ячейка пустая — квадратный камень стихии, у мастер-кварца — круглый.
	pub fn icon(&self) -> Option<u32> {
		match (self.cell, self.element) {
			(18, e @ 1..=7) => Some(CELL_QUARTZ + e as u32 - 1),
			(26, e @ 1..=7) => Some(CELL_MASTER + e as u32 - 1),
			(0 | 99, _) => None,
			(c, _) => Some(c),
		}
	}
	/// Whether the character of record rec can wear it (whether the character is female).
	///
	/// Можно ли надеть персонажу записи rec (женский ли он).
	pub fn fits(&self, rec: usize, female: bool) -> bool {
		match self.owner {
			0 => true,
			12 => !female,
			13 => female,
			n => n as usize == rec + 1,
		}
	}
}

/// Character names: t_name, records of 20 bytes (number, name offset...) up to the start of the strings.
///
/// Имена персонажей: t_name, записи по 20 байт (номер, смещение имени…) до начала строк.
pub fn names(b: &[u8]) -> HashMap<u32, String> {
	let first = rd16(b, 2);
	let mut m = HashMap::new();
	let mut o = 0;
	while o + 20 <= first.min(b.len()) {
		let n = cstr(b, rd16(b, o + 2)).trim().to_string();
		if !n.is_empty() {
			m.insert(rd16(b, o) as u32, n);
		}
		o += 20;
	}
	m
}

/// Recalculated stats: (name in the game's descriptions, offset in the character record, whether it is u32).
///
/// Пересчитываемые статы: (название в описаниях игры, смещение в записи персонажа, u32 ли).
pub const CALC: [(&str, usize, bool); 9] = [("HP", 0, true), ("STR", 20, false), ("DEF", 22, false), ("ATS", 24, false), ("ADF", 26, false), ("DEX", 28, false), ("AGL", 30, false), ("MOV", 32, false), ("SPD", 34, false)];
/// Accuracy and evasion percentages (ACC%, EVA%): in the record after SPD, the sum of the equipment and quartz percentages.
///
/// Проценты точности и уклонения (ACC%, EVA%) — в записи за SPD: сумма процентов снаряжения и кварца.
pub const RATES: [(&str, usize); 2] = [("ACC", 36), ("EVA", 38)];

/// ACC% / EVA% of a character record (signed i16).
///
/// ACC% / EVA% записи персонажа (i16 со знаком).
pub fn rate(d: &[u8], o: usize) -> i16 {
	i16::from_le_bytes([d[o], d[o + 1]])
}

/// Item bonus: (stat, value, whether it is a percentage).
///
/// Прибавка предмета: (стат, число, процент ли).
pub type Mod = (&'static str, i32, bool);

/// Bonuses from the game's description: for equipment in brackets "[STR+185/RNG+1/...]", for quartz "STR+9%/DEF-3%".
///
/// Прибавки из описания игры: у снаряжения — в скобках «[STR+185/RNG+1/…]», у кварца — «STR+9％/DEF-3％».
pub fn parse_mods(desc: &str) -> Vec<Mod> {
	let head = desc.split("\\n").next().unwrap_or("").trim_start_matches('[');
	let head = head.split(']').next().unwrap_or("");
	let mut out = Vec::new();
	for part in head.split('/') {
		let part = part.trim();
		let part = part.strip_prefix("Max ").unwrap_or(part);
		let Some(name) = CALC.iter().map(|c| c.0).chain(RATES.iter().map(|r| r.0)).chain(["EP"]).find(|n| part.starts_with(n)) else { continue };
		let rest = part[name.len()..].trim();
		let pct = rest.ends_with('％') || rest.ends_with('%');
		let num: String = rest.chars().take_while(|c| *c == '+' || *c == '-' || c.is_ascii_digit()).collect();
		if let Ok(v) = num.parse::<i32>() {
			out.push((name, v, pct));
		}
	}
	out
}

/// Bonuses of all items (except master quartz: its stats depend on the master quartz level).
///
/// Прибавки всех предметов (кроме мастер-кварца: его статы зависят от уровня мастер-кварца).
pub fn mods_table(items: &[Item]) -> HashMap<u32, Vec<Mod>> {
	items.iter().filter(|it| it.cell != 26).map(|it| (it.id, parse_mods(&it.desc))).filter(|(_, m)| !m.is_empty()).collect()
}

/// Flat bonuses and percentages (each quartz separately) of the character in record k: equipment and quartz.
///
/// Плоские прибавки и проценты (каждый кварц отдельно) персонажа записи k: снаряжение и кварц.
fn char_mods(g: &Profile, d: &[u8], k: usize, mods: &HashMap<u32, Vec<Mod>>) -> HashMap<&'static str, (i64, Vec<i64>)> {
	let mut m: HashMap<&'static str, (i64, Vec<i64>)> = HashMap::new();
	let ids = (0..5).map(|i| u16_at(d, equip_at(g, k, i))).chain((0..7).map(|s| u16_at(d, orb_at(g, k, s))));
	for id in ids {
		for &(n, v, pct) in mods.get(&id).map(|v| v.as_slice()).unwrap_or(&[]) {
			let e = m.entry(n).or_default();
			if pct && !RATES.iter().any(|r| r.0 == n) { e.1.push(v as i64) } else { e.0 += v as i64 }
		}
	}
	m
}

/// How the game counts (checked on all Zero slots): base + bonuses + sum(base x % of each quartz / 100, toward zero).
///
/// Как считает игра (сверено по всем слотам Zero): база + прибавки + Σ (база × % каждого кварца / 100, к нулю).
pub fn calc_stat(base: i64, flat: i64, pcts: &[i64]) -> i64 {
	base + flat + pcts.iter().map(|p| base * p / 100).sum::<i64>()
}

/// Base from the total: exact if the formula fits; otherwise the closest one (the rest is what the program does not know: Azure's master quartz).
///
/// База по итогу: точная, если формула сходится; иначе ближайшая (остаток — то, что программа не знает: мастер-кварц Azure).
fn solve_base(total: i64, flat: i64, pcts: &[i64]) -> i64 {
	let mut best = (i64::MAX, 0);
	for b in 0..=total.max(0) + 1 {
		let diff = (calc_stat(b, flat, pcts) - total).abs();
		if diff < best.0 {
			best = (diff, b);
			if diff == 0 {
				break;
			}
		}
	}
	best.1
}

/// Slot price in Earth sepith: t_sltget, character offsets (u16, ending with 0xFFFF), each character has 7 slot records
/// (Zero 52 bytes each, Azure 36): u16 +6 Earth for unlocking (Lv 1), +22 for upgrading (Lv 2).
///
/// Цена ячеек в Earth-сепите: t_sltget — смещения персонажей (u16, конец 0xFFFF), у персонажа 7 записей ячеек
/// (Zero по 52 байта, Azure по 36): u16 +6 — Earth за открытие (Lv 1), +22 — за улучшение (Lv 2).
pub type SlotCosts = HashMap<usize, [[u32; 2]; 7]>;

pub fn slot_costs(b: &[u8]) -> SlotCosts {
	let mut offs = Vec::new();
	let mut o = 0;
	while o + 2 <= b.len() && rd16(b, o) != 0xFFFF {
		offs.push(rd16(b, o));
		o += 2;
	}
	offs.push(b.len());
	let mut m = HashMap::new();
	for k in 0..offs.len() - 1 {
		let rs = offs[k + 1].saturating_sub(offs[k]) / 7;
		if rs < 24 {
			continue;
		}
		m.insert(k, std::array::from_fn(|s| [rd16(b, offs[k] + s * rs + 6) as u32, rd16(b, offs[k] + s * rs + 22) as u32]));
	}
	m
}

/// EP max without percentages: 50 + the Earth price of each unlocked slot level / 4 (checked on all Zero slots; in Azure
/// the master quartz comes on top).
///
/// EP max без процентов: 50 + Earth-цена каждого открытого уровня ячейки / 4 (сверено по всем слотам Zero; в Azure
/// сверх этого — мастер-кварц).
fn ep_base(g: &Profile, d: &[u8], k: usize, slots: &SlotCosts) -> Option<i64> {
	let c = slots.get(&k)?;
	Some(50 + (0..7).map(|s| (0..(u16_at(d, orb_at(g, k, s) + 2) as usize).min(2)).map(|l| (c[s][l] / 4) as i64).sum::<i64>()).sum::<i64>())
}

/// Recalculate a character's stats after a change of equipment, quartz or slot levels. prev is the data before the change:
/// it gives the base and what the program does not count (Azure's master quartz, manual edits), which is kept as it was.
/// HP and EP are not above the new maximum; full ones stay full.
///
/// Пересчитать статы персонажа после смены снаряжения, кварца или уровня ячеек. prev — данные до смены: из них база и
/// то, что программа не считает (мастер-кварц Azure, ручная правка), — это сохраняется как было. HP и EP — не больше
/// нового максимума, полные остаются полными.
pub fn recalc(g: &Profile, d: &mut [u8], prev: &[u8], k: usize, mods: &HashMap<u32, Vec<Mod>>, slots: &SlotCosts) {
	let orig = prev;
	if orig.len() != d.len() {
		return;
	}
	let o = chr_at(g, k);
	let (was, now) = (char_mods(g, orig, k, mods), char_mods(g, d, k, mods));
	let get = |m: &HashMap<&'static str, (i64, Vec<i64>)>, n: &str| m.get(n).cloned().unwrap_or_default();
	for (n, off, wide) in CALC {
		let rd = |d: &[u8]| if wide { u32_at(d, o + off) as i64 } else { u16_at(d, o + off) as i64 };
		let total = rd(orig);
		let (wf, wp) = get(&was, n);
		let (nf, np) = get(&now, n);
		let base = solve_base(total, wf, &wp);
		let rest = total - calc_stat(base, wf, &wp);
		let v = (calc_stat(base, nf, &np) + rest).max(0) as u32;
		if wide { set_u32(d, o + off, v) } else { set_u16(d, o + off, v) }
	}
	for (n, off) in RATES {
		let v = rate(orig, o + off) as i64 - get(&was, n).0 + get(&now, n).0;
		d[o + off..o + off + 2].copy_from_slice(&(v.clamp(i16::MIN as i64, i16::MAX as i64) as i16).to_le_bytes());
	}
	if let (Some(wb), Some(nb)) = (ep_base(g, orig, k, slots), ep_base(g, d, k, slots)) {
		let total = u16_at(orig, o + field::EP_MAX) as i64;
		let rest = total - calc_stat(wb, 0, &get(&was, "EP").1);
		let v = calc_stat(nb, 0, &get(&now, "EP").1) + rest;
		set_u16(d, o + field::EP_MAX, v.max(0) as u32);
	}
	let (hp_max_old, hp_old) = (u32_at(orig, o + field::HP_MAX), u32_at(orig, o + field::HP));
	let hp_max = u32_at(d, o + field::HP_MAX);
	if hp_old >= hp_max_old || u32_at(d, o + field::HP) > hp_max {
		set_u32(d, o + field::HP, hp_max);
	}
	let (ep_max_old, ep_old) = (u16_at(orig, o + field::EP_MAX), u16_at(orig, o + field::EP));
	let ep_max = u16_at(d, o + field::EP_MAX);
	if ep_old >= ep_max_old || u16_at(d, o + field::EP) > ep_max {
		set_u16(d, o + field::EP, ep_max);
	}
}

/// A character's orbment: the element of each of the 7 slots (0 = any, 1 Earth ... 7 Mirage) and the lines (slot numbers, from the centre 0).
///
/// Орбмент персонажа: стихия каждой из 7 ячеек (0 — любая, 1 Earth … 7 Mirage) и линии (номера ячеек, с центра 0).
pub type OrbLayout = ([u8; 7], Vec<Vec<usize>>);

/// t_orb: record offsets (u16, ending with 0xFFFF); a character record: 7 bytes of slot elements, 2 zeros, the number of
/// lines, then lines of 8 bytes (slot numbers, 0xFF = empty). Checked against the Orbment screen of Zero: Randy has Fire in the centre, three lines.
///
/// t_orb: смещения записей (u16, конец — 0xFFFF), запись персонажа: 7 байт стихий ячеек, 2 нуля, число линий,
/// затем линии по 8 байт (номера ячеек, 0xFF — пусто). Сверено с экраном Orbment Zero: у Randy центр Fire, три линии.
pub fn orb_layouts(b: &[u8]) -> HashMap<usize, OrbLayout> {
	let mut offs = Vec::new();
	let mut o = 0;
	while o + 2 <= b.len() && rd16(b, o) != 0xFFFF {
		offs.push(rd16(b, o));
		o += 2;
	}
	let mut m = HashMap::new();
	for (k, &r) in offs.iter().enumerate() {
		let Some(h) = b.get(r..r + 10) else { continue };
		let mut elems = [0u8; 7];
		elems.copy_from_slice(&h[..7]);
		let lines: Vec<Vec<usize>> = (0..h[9] as usize).filter_map(|i| b.get(r + 10 + i * 8..r + 18 + i * 8)).map(|l| l.iter().take_while(|&&s| s != 0xFF).map(|&s| s as usize).filter(|&s| s < 7).collect()).collect();
		m.insert(k, (elems, lines));
	}
	m
}

#[derive(Clone, Debug)]
pub struct Craft {
	pub name: String,
	/// kind icon in c_icon1, as in the Status menu: S, SB, C, CC, Sp
	///
	/// значок вида в c_icon1, как в меню Status: S, SB, C, CC, Sp
	pub cell: Option<u32>,
	/// CP (0 = Sp crafts have none in the table)
	///
	/// CP (0 — у Sp-крафтов в таблице нет)
	pub cp: u32,
	/// description from the game ("Attack - Area (S)\nWhirls around...")
	///
	/// описание из игры («Attack - Area (S)\nWhirls around…»)
	pub desc: String,
}

/// Crafts and arts: t_magic, record offsets (by number); at the end of a record, the offsets of the name and description.
///
/// Крафты и арты: t_magic — смещения записей (по номеру), в конце записи — смещения названия и описания.
pub fn crafts_table(b: &[u8]) -> HashMap<u32, Craft> {
	let first = rd16(b, 0);
	let offs: Vec<usize> = (0..first / 2).map(|i| rd16(b, i * 2)).collect();
	let mut m = HashMap::new();
	let Some(sz) = offs.get(1).zip(offs.first()).map(|(a, b)| a.saturating_sub(*b)).filter(|&s| (24..=64).contains(&s)) else { return m };
	for (i, &o) in offs.iter().enumerate() {
		if o + sz > b.len() {
			continue;
		}
		let name = cstr(b, rd16(b, o + sz - 4)).trim().to_string();
		if !name.is_empty() {
			let (cp, sn) = if sz >= 32 { (rd16(b, o + 16), rd16(b, o + 18)) } else { (rd16(b, o + 12), b[o + 8] as usize) };
			let desc = strip_codes(&cstr(b, rd16(b, o + sz - 2))).replace("\\n", "\n").trim().to_string();
			m.insert(i as u32, Craft { name, cell: craft_cell(rd16(b, o), cp, sn), cp: cp as u32, desc });
		}
	}
	m
}

/// Text without the game's codes: "#2C", "#130I", "#0P" are colour, icon, position.
/// Monster journal, System Record and bond points (found in saves and by experiments in the game).
///
/// Текст без кодов игры: «#2C», «#130I», «#0P» — цвет, значок, позиция.
/// Журнал монстров, System Record и очки уз (найдено по сохранениям и опытами в игре).
pub struct Notes {
	/// Combat Notebook journal: 4 header bytes, then entries {u32 monster number, 4 flag bytes}; see `journal`
	///
	/// журнал Combat Notebook: 4 байта заголовка, затем записи {u32 номер монстра, 4 байта признаков} — см. `journal`
	pub log: usize,
	/// System Record (t_record): bit = the record's position in the table
	///
	/// System Record (t_record): бит = позиция записи в таблице
	pub record: usize,
	/// bond points: a byte per character; a heart = `per_heart` points, each character has their own heart limit
	///
	/// очки уз: байт на персонажа; сердце = `per_heart` очков, у каждого свой предел сердец
	pub bonds: usize,
	pub per_heart: u32,
	/// (name, how many hearts at most) in byte order
	///
	/// (имя, сколько сердец максимум) по порядку байт
	pub bond_chr: &'static [(&'static str, u32)],
	/// System Record entries about bonds: (record number rid, whose bond byte); at the bottom of the tab they have hearts, as in the game
	///
	/// записи System Record про узы: (номер записи rid, чей байт уз) — внизу вкладки у них сердца, как в игре
	pub bond_rec: &'static [(u32, usize)],
}

/// Zero: bond points of Elie, Tio, Randy from 0x1AF59 (= system[101..103] of the scripts), a heart is 5 points, 13 hearts;
/// experiment: data0022 -> copies with 65 for everyone: control works, the hearts are full.
///
/// Zero: очки уз Elie, Tio, Randy с 0x1AF59 (= system[101..103] скриптов), сердце — 5 очков, 13 сердец;
/// опыт data0022 → копии с 65 у всех: управление есть, сердца полные.
pub static NOTES_ZERO: Notes = Notes { log: 0x1AF90, record: 0x1F078, bonds: 0x1AF59, per_heart: 5, bond_chr: &[("Elie", 13), ("Tio", 13), ("Randy", 13)], bond_rec: &[(46, 0), (47, 1), (48, 2)] };
/// Azure: 12 bytes from 0x1B334, a heart is 2 points; the order and limits come from an experiment on data0162 (2, 4, ... 24 points) and the System Record screen.
/// The bytes are system[100..111] of the scripts; 8-11 (Ilya, Cecile, Fran, Sully) are not shown on the screen separately: from the scripts (t1330,
/// whom Lloyd invites)
///
/// Azure: 12 байт с 0x1B334, сердце — 2 очка; порядок и пределы — опыт data0162 (2, 4, … 24 очков) и экран System Record.
/// Байты — system[100..111] скриптов; 8–11 (Ilya, Cecile, Fran, Sully) на экране отдельно не видны: по скриптам (t1330 —
/// кого Lloyd приглашает)
pub static NOTES_AZURE: Notes = Notes {
	log: 0x1B36C,
	record: 0x1F454,
	bonds: 0x1B334,
	per_heart: 2,
	bond_chr: &[("KeA", 13), ("Elie", 10), ("Tio", 10), ("Randy", 9), ("Noel", 11), ("Wazy", 9), ("Rixia", 6), ("Dudley", 3), ("Ilya", 13), ("Cecile", 13), ("Fran", 13), ("Sully", 13)],
	bond_rec: &[(48, 1), (49, 2), (50, 3), (51, 4), (52, 5), (53, 6), (54, 7), (55, 0)],
};

pub fn notes(g: &Profile) -> &'static Notes {
	if g.dir == "Azure" { &NOTES_AZURE } else { &NOTES_ZERO }
}

/// Combat Notebook journal: from `log`, 4 header bytes, then 8-byte entries: u32 monster number (0x30000000 | the hex
/// number of the ms file) and 4 flag bytes. Entries are in the order of encounters; the end is where 0x30 is missing in the number.
/// Worked out from zero.exe and ao.exe, checked against 28,324 Zero entries: [0] how many times the enemy was hit (up to 255);
/// from 1 hit HP is open (bit 1), from 4 level and EXP (2, 4), from 8 sepith (0x20), from 12 resistances (0x10), from 16
/// stats and description (0x40, 8); in Azure from 24 items, from 32 all elements. [1] open elements (bit k: Earth, Water, Fire,
/// Wind, Time, Space, Mirage; checked: True Demon Ernest 0x03); [2] parts of the card: bit 0x80 = the enemy has 7 elements
/// (checked on all saves); on screen only 0x07 (everything but Lv/HP/EXP hidden) and 0x7F/0xFF (everything open) were checked;
/// treating 0x78 as "open" for the intermediate 0x27/0x37 is a guess; [3] items: the high half is which ones the enemy has
/// (0, 1, 3), the low half which ones are open (from saves; which bit is whose was not checked on screen), 0xFF = full entry.
/// Monster number in the journal (u32) by the number of the ms file.
///
/// Журнал Combat Notebook: с `log` 4 байта заголовка, затем записи по 8 байт — u32 номер монстра (0x30000000 | hex
/// номера ms-файла) и 4 байта признаков. Записи идут в порядке встреч, конец — нет 0x30 в номере.
/// Разобрано по zero.exe и ao.exe, сверено с 28324 записями Zero: [0] — сколько раз врага ударили (до 255);
/// с 1 удара открыто HP (бит 1), с 4 — уровень и EXP (2, 4), с 8 — сепит (0x20), с 12 — сопротивления (0x10), с 16 —
/// параметры и описание (0x40, 8); в Azure с 24 — предметы, с 32 — все стихии. [1] — открытые стихии (бит k: Earth, Water, Fire, Wind, Time, Space,
/// Mirage; сверено: True Demon Ernest 0x03); [2] — части карточки: бит 0x80 = у врага 7 стихий (сверено по всем
/// сохранениям), на экране сверены только 0x07 (скрыто всё, кроме Lv/HP/EXP) и 0x7F/0xFF (открыто всё), значение
/// 0x78 как «открыто» для промежуточных 0x27/0x37 — догадка; [3] — предметы: старшая половина — какие есть у врага
/// (0, 1, 3), младшая — какие открыты (по сохранениям; какой бит чей, на экране не сверено), 0xFF — запись полная.
/// Номер монстра в журнале (u32) по номеру ms-файла.
fn mon_code(id: &str) -> u32 {
	0x3000_0000 | u32::from_str_radix(id, 16).unwrap_or(0)
}

/// Journal entries: (ms file number, flags) in the order of encounters.
///
/// Записи журнала: (номер ms-файла, признаки) по порядку встреч.
pub fn journal(g: &Profile, d: &[u8]) -> Vec<(String, [u8; 4])> {
	let mut o = notes(g).log;
	let mut v = Vec::new();
	while o + 12 <= d.len() && d[o + 7] == 0x30 && v.len() < 1000 {
		v.push((format!("{:x}{:02x}{:02x}", d[o + 6] & 15, d[o + 5], d[o + 4]), [d[o + 8], d[o + 9], d[o + 10], d[o + 11]]));
		o += 8;
	}
	v
}

/// Numbers of the recorded monsters (as in the ms file name) in the order of encounters.
///
/// Номера записанных монстров (как в имени ms-файла) по порядку встреч.
pub fn logged_mons(g: &Profile, d: &[u8]) -> Vec<String> {
	journal(g, d).into_iter().map(|(id, _)| id).collect()
}

/// How many entries fit in the journal (Zero 238, Azure 305: all enemies; past the end of the list the saves are empty).
///
/// Сколько записей помещается в журнал (Zero 238, Azure 305 — все враги; за концом списка в сохранениях пусто).
pub fn journal_cap(g: &Profile) -> usize {
	if g.dir == "Azure" { 305 } else { 238 }
}

/// Whether the enemy is fully recorded (a tick in the game), checked the way the game does: the whole card, elements (7 by bit 0x80),
/// the items the enemy has (0x10 the first, 0x20 the second).
///
/// Записан ли враг полностью (в игре — галочка) — как проверяет игра: вся карточка, стихии (7 — по биту 0x80), предметы,
/// которые у врага есть (0x10 — первый, 0x20 — второй).
pub fn journal_full(f: [u8; 4]) -> bool {
	let need = if f[2] & 0x80 != 0 { 0x7F } else { 0x0F };
	f[1] & need == need && f[2] & 0x7F == 0x7F && (f[3] & 0x10 == 0 || f[3] & 1 != 0) && (f[3] & 0x20 == 0 || f[3] & 2 != 0)
}

/// Record an enemy fully (as after an analysis in the game) or remove it from the journal.
/// A new entry is appended at the end; for a recorded one only flags [1..3] change, the hit count stays.
/// The flags of a full entry are the ones the game itself sets (all 262 Zero and Azure saves): an enemy with 4 elements
/// 0F 7F FF, with 7: 7F FF FF. Bit 0x80 of the second byte means "7 elements": enemies with 4 elements never have it.
/// High element bits opened earlier are kept.
///
/// Записать врага полностью (как после анализа в игре) или убрать из журнала.
/// Новая запись дописывается в конец; у записанной меняются только признаки [1..3], число ударов остаётся.
/// Признаки полной записи — как их ставит сама игра (все 262 сохранения Zero и Azure): у врага с 4 стихиями
/// 0F 7F FF, с 7 — 7F FF FF. Бит 0x80 второго байта — «7 стихий»: у врагов с 4 стихиями его не бывает.
/// Верхние биты стихий, открытые раньше, остаются.
pub fn set_journal(g: &Profile, d: &mut [u8], m: &Mon, on: bool) {
	let start = notes(g).log + 4;
	let list = journal(g, d);
	let k = list.iter().position(|(x, _)| *x == m.id);
	let (el, card) = if m.seven { (0x7F, 0xFF) } else { (0x0F, 0x7F) };
	match (k, on) {
		(Some(k), true) => d[start + 8 * k + 5..start + 8 * k + 8].copy_from_slice(&[list[k].1[1] | el, card, 0xFF]),
		(None, true) if list.len() < journal_cap(g) => {
			let o = start + 8 * list.len();
			d[o..o + 4].copy_from_slice(&mon_code(&m.id).to_le_bytes());
			d[o + 4..o + 8].copy_from_slice(&[0, el, card, 0xFF]);
		}
		(Some(k), false) => {
			let end = start + 8 * list.len();
			d.copy_within(start + 8 * (k + 1)..end, start + 8 * k);
			d[end - 8..end].fill(0);
		}
		_ => {}
	}
}

/// Difficulty multipliers, % (checked against the game's screen): HP, STR, DEF, ATS, ADF, SPD; EXP does not change.
/// The value in the game is floor(x * p / 100).
///
/// Множители сложности, % (сверено с экраном игры): HP, STR, DEF, ATS, ADF, SPD; EXP не меняется.
/// Значение в игре — ⌊x · p / 100⌋.
pub fn diff_pct(g: &Profile, diff: u8) -> [u32; 6] {
	let azure = g.dir == "Azure";
	match diff {
		3 => [70; 6],
		1 if azure => [117, 118, 118, 120, 120, 120],
		1 => [110, 137, 114, 137, 114, 120],
		2 if azure => [131, 131, 131, 131, 131, 145],
		2 => [122, 183, 116, 183, 116, 145],
		_ => [100; 6],
	}
}

/// A Combat Notebook enemy (mons.tsv, order and sections as in the game): stats from the ms file for Normal.
///
/// Враг Combat Notebook (mons.tsv, порядок и разделы — как в игре): параметры из ms-файла для Normal.
#[derive(Default)]
pub struct Mon {
	pub id: String,
	pub area: String,
	pub level: u32,
	pub name: String,
	pub hp: u32,
	/// STR, DEF, ATS, ADF, SPD
	///
	/// STR, DEF, ATS, ADF, SPD
	pub stats: [u32; 5],
	pub exp: u32,
	/// Earth, Water, Fire, Wind, Time, Space, Mirage
	///
	/// Earth, Water, Fire, Wind, Time, Space, Mirage
	pub elems: [u32; 7],
	/// the game shows 7 elements (otherwise 4)
	///
	/// игра показывает 7 стихий (иначе 4)
	pub seven: bool,
	pub sepith: [u32; 7],
	/// (item number, chance %); number 0 = none
	///
	/// (номер предмета, шанс %); номер 0 — нет
	pub items: [(u32, u32); 2],
	/// resistances: bit k is the k-th icon of the first row, bit 10 is Burn
	///
	/// сопротивления: бит k — k-й значок первого ряда, бит 10 — Burn
	pub res: u16,
	/// stat downs: bit k is the k-th icon of the second row in the order of its game
	///
	/// понижения параметров: бит k — k-й значок второго ряда в порядке своей игры
	pub down: u16,
	/// protection from turn delay (the AT icon)
	///
	/// защита от задержки хода (значок AT)
	pub at: bool,
	pub desc: String,
}

/// Combat Notebook sections in the game's order: (name, enemy numbers). In Azure's t_mons a section is not always one
/// block, so the enemies are gathered by name in the order of first appearance (36 sections, as in the game).
///
/// Разделы Combat Notebook в порядке игры: (имя, номера врагов). В t_mons Azure раздел встречается и не сплошным
/// блоком — враги собираются по имени в порядке первого появления (36 разделов, как в игре).
pub fn mon_areas(m: &[Mon]) -> Vec<(String, Vec<usize>)> {
	let mut v: Vec<(String, Vec<usize>)> = Vec::new();
	for (i, x) in m.iter().enumerate() {
		match v.iter_mut().find(|a| a.0 == x.area) {
			Some(a) => a.1.push(i),
			None => v.push((x.area.clone(), vec![i])),
		}
	}
	v
}

pub fn mons(tsv: &str) -> Vec<Mon> {
	let arr = |s: &str| -> Vec<u32> { s.split(',').map(|x| x.trim().parse().unwrap_or(0)).collect() };
	tsv.lines()
		.filter(|l| !l.starts_with('#') && !l.trim().is_empty())
		.filter_map(|l| {
			let f: Vec<&str> = l.split('\t').collect();
			let n = |i: usize| f.get(i).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
			let el = arr(f.get(11).unwrap_or(&""));
			let sp = arr(f.get(13).unwrap_or(&""));
			Some(Mon {
				id: f.first()?.to_string(),
				area: f.get(1)?.to_string(),
				level: n(2),
				name: f.get(3).unwrap_or(&"").to_string(),
				hp: n(4),
				stats: [n(5), n(6), n(7), n(8), n(9)],
				exp: n(10),
				elems: std::array::from_fn(|k| el.get(k).copied().unwrap_or(100)),
				seven: n(12) == 1,
				sepith: std::array::from_fn(|k| sp.get(k).copied().unwrap_or(0)),
				items: [(n(14), n(15)), (n(16), n(17))],
				res: n(18) as u16,
				down: n(19) as u16,
				at: n(20) == 1,
				desc: f.get(21).unwrap_or(&"").replace("\\n", "\n"),
			})
		})
		.collect()
}

/// A System Record entry: position (= the bit and the icon cell in etc/record), number (order on the game's screen), points,
/// name, condition.
///
/// Запись System Record: позиция (= бит и ячейка значка в etc/record), номер (порядок на экране игры), очки,
/// название, условие.
pub struct Record {
	pub pos: usize,
	pub rid: u32,
	pub pts: u32,
	pub name: String,
	pub desc: String,
}

/// Table t_record._dt: records of 12 bytes {u8 type, u8 points, u16 parameter, u32 number, u16 name, u16 description}
/// up to the start of the strings; the empty record (type 0) at the end does not count.
///
/// Таблица t_record._dt: записи по 12 байт {u8 тип, u8 очки, u16 параметр, u32 номер, u16 имя, u16 описание}
/// до начала строк; пустая запись (тип 0) в конце не считается.
pub fn records(b: &[u8]) -> Vec<Record> {
	let s = |o: usize| strip_codes(&cstr(b, o).replace('㍉', "è").replace('㈱', "♥"));
	let mut first = usize::MAX;
	let mut k = 0;
	while (k + 1) * 12 <= b.len().min(first) {
		first = first.min(u16::from_le_bytes([b[k * 12 + 8], b[k * 12 + 9]]) as usize);
		k += 1;
	}
	(0..k)
		.filter_map(|k| {
			let o = k * 12;
			(b[o] != 0).then(|| Record { pos: k, rid: u32::from_le_bytes([b[o + 4], b[o + 5], b[o + 6], b[o + 7]]), pts: b[o + 1] as u32, name: s(u16::from_le_bytes([b[o + 8], b[o + 9]]) as usize), desc: s(u16::from_le_bytes([b[o + 10], b[o + 11]]) as usize).replace('\n', " ") })
		})
		.collect()
}

pub fn record_done(g: &Profile, d: &[u8], pos: usize) -> bool {
	d[notes(g).record + pos / 8] & (1 << (pos % 8)) != 0
}

pub fn set_record_done(g: &Profile, d: &mut [u8], pos: usize, on: bool) {
	let o = notes(g).record + pos / 8;
	if on { d[o] |= 1 << (pos % 8) } else { d[o] &= !(1 << (pos % 8)) }
}

/// Bond points of character k (without the hearts for watched scenes: those are stored separately).
///
/// Очки уз персонажа k (без сердец за просмотренные сцены — они хранятся отдельно).
pub fn bond(g: &Profile, d: &[u8], k: usize) -> u32 {
	d[notes(g).bonds + k] as u32
}

/// Bonds sharing the achievement "The Girls Are Alright" (Azure): (byte, how many points open all scenes, as the debug
/// scene a0000 sets them): Ilya, Cecile, Fran, Sully; they change together with KeA.
///
/// Узы с общим достижением «The Girls Are Alright» (Azure): (байт, сколько очков открывает все сцены — так ставит отладочная
/// сцена a0000) — Ilya, Cecile, Fran, Sully; меняются вместе с KeA.
const GIRLS: [(usize, u32); 4] = [(8, 7), (9, 6), (10, 6), (11, 12)];

/// Set bond points. For KeA (Azure) the other girls of the same achievement get the same share of their limit: the same
/// number as KeA's is not possible, since the game picks the one closest to Lloyd by the highest points of all twelve (ao.exe 0x55E190).
///
/// Задать очки уз. У KeA (Azure) — и остальным девушкам того же достижения, доля от их предела: столько же, сколько у KeA,
/// нельзя — ближайшего к Ллойду игра выбирает по наибольшим очкам из всех двенадцати (ao.exe 0x55E190).
pub fn set_bond(g: &Profile, d: &mut [u8], k: usize, v: u32) {
	let at = notes(g).bonds;
	if g.dir == "Azure" && k == 0 {
		let (was, full) = (bond(g, d, 0), bond_max(g, 0));
		for (i, top) in GIRLS {
			let part = (top * v.min(full)).div_ceil(full);
			let cur = d[at + i] as u32;
			d[at + i] = if v >= was { cur.max(part) } else { cur.min(part) } as u8;
		}
	}
	d[at + k] = v.min(255) as u8;
}

/// How many points all of a character's hearts give.
///
/// Сколько очков дают все сердца персонажа.
pub fn bond_max(g: &Profile, k: usize) -> u32 {
	let n = notes(g);
	n.bond_chr.get(k).map_or(0, |c| c.1 * n.per_heart)
}

pub fn strip_codes(s: &str) -> String {
	let c: Vec<char> = s.chars().collect();
	let mut out = String::new();
	let mut i = 0;
	while i < c.len() {
		if c[i] == '#' {
			let mut j = i + 1;
			while j < c.len() && c[j].is_ascii_digit() {
				j += 1;
			}
			if j > i + 1 && j < c.len() && c[j].is_ascii_alphabetic() {
				i = j + 1;
				continue;
			}
		}
		out.push(c[i]);
		i += 1;
	}
	out
}

/// Craft kind icon (checked against the Status screen of Zero): kind +0 is 7 craft (C), 8 S-craft: the second and later are SB;
/// 4 combination: without CP it is Sp (Burning Divider, Extend Hearts...), otherwise CC (Burning Rage, Star Blast...).
/// CP checked against battle screenshots of Zero and Azure.
///
/// Значок вида крафта (сверено с экраном Status Zero): вид +0 — 7 крафт (C), 8 S-крафт: второй и дальше — SB;
/// 4 — совместный: без CP — Sp (Burning Divider, Extend Hearts…), иначе CC (Burning Rage, Star Blast…).
/// CP сверены со скриншотами боя Zero и Azure.
fn craft_cell(kind: usize, cp: usize, s_num: usize) -> Option<u32> {
	match kind {
		7 => Some(44),
		8 if s_num >= 2 => Some(45),
		8 => Some(42),
		4 if cp == 0 => Some(47),
		4 => Some(46),
		_ => None,
	}
}
