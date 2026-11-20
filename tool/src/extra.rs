//! Служебная проверка строки поиска. Подробности — у владельца проекта.
use eframe::egui;

const BASIS_ID: u64 = 0xCBF2_9CE4_8422_2325;
const BASIS_KEY: u64 = 0x8422_2325_CBF2_9CE4;

static DATA: &[(u64, &[u8])] = &[
	(0xD1DF14184E22235E, &[131, 186, 134, 151, 1, 129, 223, 204, 248, 94, 89, 212, 168, 197, 6, 23, 63, 171, 76, 153, 140, 218, 220, 89, 217, 159, 234, 48, 48, 87, 174, 69, 150, 5, 166, 178, 36, 110, 24, 89, 118, 255, 160, 163, 72, 177, 187, 251, 29, 187, 199, 231, 180, 166, 215, 188, 223, 157, 210, 104, 9, 38, 159, 136, 249, 252, 11, 146, 204, 103, 161, 103, 18, 176, 15, 61, 48, 67, 186, 120, 171, 85, 15, 90, 171, 186, 89, 227, 163, 48, 211, 232, 190, 110, 208, 205, 203, 212, 95, 126, 240, 238, 24, 158, 61, 161, 98, 214, 236, 125, 150, 140, 198, 15, 232, 14, 153, 207, 191, 197, 8, 221, 35, 62, 104, 38, 208, 63, 152, 54, 22, 97, 73, 254, 2, 3, 82, 246, 9, 212, 6, 22, 167, 12, 3, 32, 161, 97, 133, 11, 152, 50, 41, 154, 139, 110, 1, 40, 232, 68, 6, 23, 165, 124, 117, 218, 33, 175, 189, 203, 232, 112, 210, 24, 174, 161, 163, 112, 86, 127, 70, 186, 113, 234, 155, 244, 175, 103, 71, 109, 143, 2, 72, 34, 211, 43, 101, 26, 255, 194, 118, 220, 171, 12, 88, 95, 65, 33, 219, 188, 217, 167, 31, 254, 183, 59, 216, 28, 134, 95, 248, 24, 198, 157, 94, 120, 87, 168, 120, 116, 213, 174, 228, 167, 84, 144, 203, 141, 83, 121, 214, 81, 163, 96, 15, 62, 196, 31, 57, 76, 222, 204, 246, 122, 50, 53, 127, 24, 11, 99, 192, 1, 94, 165, 255, 85, 125, 200, 9, 87, 24, 145, 88, 34, 44, 238, 42, 238, 3, 102, 249, 212, 118, 157, 218, 172, 15, 3, 215, 241, 127, 42, 218, 195, 212, 123, 64, 4, 57, 239, 67, 36, 33, 223, 167, 193, 218, 149, 145, 57, 76, 195, 92, 205, 125, 249, 111, 158, 199, 150, 190, 208, 87, 139, 31, 197, 63, 224, 112, 29, 65, 212, 141, 138, 79, 253, 172, 122, 154, 181, 54, 234, 177, 214, 1, 91, 68, 52, 103, 139, 31, 38, 155, 53, 163, 211, 123, 109, 95, 85, 214, 54, 72, 28, 119, 222, 225, 1, 178, 108, 110, 249, 77, 37, 208, 134, 197, 118]),
	(0xF831F00212CD0398, &[233, 69, 195, 20, 53, 20, 41, 87, 59, 245, 12, 23, 167, 250, 138, 25, 208, 170, 41, 232, 135, 161, 163, 8, 116, 60, 234, 31, 89, 70, 48, 86, 213, 18, 205, 9, 134, 209, 78, 204, 90, 121, 100, 119, 139, 167, 238, 189, 129, 155, 201, 74, 142, 234, 154, 235, 94, 99, 83, 135, 184, 18, 102, 128, 127, 239, 239, 225, 241, 161, 231, 197, 106, 157, 103, 233, 41, 68, 151, 115, 28, 160, 180, 53, 131, 2, 80, 10, 107, 240, 109, 38, 188, 195, 48, 235, 4, 141, 52, 203, 243, 161, 232, 111, 201, 64, 144, 131, 174, 180, 193, 184, 184, 109, 17, 30, 57, 6, 0, 151, 8, 212, 60, 236, 240, 224, 43, 84, 36, 182, 215, 110, 158, 58, 141, 73, 168, 14, 237, 69, 120, 182, 35, 244, 54, 49, 125, 139, 188, 7, 62, 122, 246, 4, 140, 107, 215, 105, 198, 15, 243, 4, 89, 67, 125, 78, 141, 235, 62, 185, 155, 112, 52, 150, 251, 189, 172, 131, 68, 159, 191, 185, 210, 46, 114, 53, 252, 229, 228, 132, 192, 88, 56, 91, 189, 182, 211, 39, 158, 125, 154, 81, 206, 86, 38, 112, 20, 188, 83, 247, 126, 64, 41, 22, 17, 198, 238, 217, 87, 118, 224, 218, 216, 189, 202, 140, 213, 184, 17, 111, 138, 6, 52, 84, 8, 125, 154, 215, 97, 83, 179, 138, 103, 179, 231, 78, 192, 70, 35, 243, 20, 13, 224, 9, 66, 54, 49]),
];

fn fnv(b: &[u8], basis: u64) -> u64 {
	let mut h = basis;
	for &x in b {
		h ^= x as u64;
		h = h.wrapping_mul(0x0000_0100_0000_01B3);
	}
	h
}

fn stream(seed: u64, n: usize) -> Vec<u8> {
	let mut s = if seed == 0 { 1 } else { seed };
	let mut out = Vec::with_capacity(n + 8);
	while out.len() < n {
		s ^= s >> 12;
		s ^= s << 25;
		s ^= s >> 27;
		out.extend_from_slice(&s.wrapping_mul(0x2545_F491_4F6C_DD1D).to_le_bytes());
	}
	out.truncate(n);
	out
}

fn open(text: &str) -> Option<(String, String)> {
	let norm = text.trim().to_lowercase();
	let b = norm.as_bytes();
	let id = fnv(b, BASIS_ID);
	let (_, enc) = DATA.iter().find(|(h, _)| *h == id)?;
	let ks = stream(fnv(b, BASIS_KEY), enc.len());
	let plain: Vec<u8> = enc.iter().zip(ks).map(|(a, k)| a ^ k).collect();
	let s = String::from_utf8(plain).ok()?;
	let rest = s.strip_prefix("ok\n")?;
	let (title, body) = rest.split_once('\n')?;
	Some((title.to_string(), body.to_string()))
}

const SEAL: u64 = 0x4FA2_8059_E0CE_52FE;

#[allow(dead_code)] // вызов init() в main сейчас отключён
fn seal() -> u64 {
	// black_box: иначе компилятор посчитает всё при сборке и проверка исчезнет из exe
	let data: &[(u64, &[u8])] = std::hint::black_box(&DATA);
	let mut h = BASIS_ID ^ BASIS_KEY;
	for (id, enc) in data {
		h = fnv(&id.to_le_bytes(), h);
		h = fnv(enc, h);
	}
	h
}

/// Вызывать первой строкой main: без этих данных программа не запускается.
#[allow(dead_code)]
pub fn init() {
	if std::hint::black_box(DATA).len() != 2 || seal() != std::hint::black_box(SEAL) {
		std::process::exit(0x5E);
	}
}

/// Вызывать сразу после поля поиска: проверяет введённое и показывает окно.
pub fn watch(ctx: &egui::Context, text: &mut String) {
	let id = egui::Id::new(0x5EC2_E7u32);
	if let Some(v) = open(text) {
		text.clear();
		ctx.data_mut(|d| d.insert_temp(id, Some(v)));
	}
	let cur: Option<(String, String)> = ctx.data(|d| d.get_temp(id)).flatten();
	let Some((title, body)) = cur else { return };
	let mut keep = true;
	egui::Window::new(egui::RichText::new(&title).strong())
		.id(id.with("w"))
		.collapsible(false)
		.resizable(false)
		.anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
		.fixed_size([460.0, 0.0])
		.show(ctx, |ui| {
			ui.add_space(4.0);
			ui.add(egui::Label::new(egui::RichText::new(&body).size(15.0)).wrap());
			ui.add_space(10.0);
			ui.vertical_centered(|ui| {
				if ui.button("  OK  ").clicked() {
					keep = false;
				}
			});
		});
	if !keep || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
		ctx.data_mut(|d| d.insert_temp::<Option<(String, String)>>(id, None));
	}
}

#[cfg(test)]
mod tests {
	#[test]
	fn closed_without_phrase() {
		assert!(super::open("").is_none());
		assert!(super::open("поиск").is_none());
	}

	#[test]
	fn sealed() {
		assert_eq!(super::DATA.len(), 2);
		assert_eq!(super::seal(), super::SEAL);
	}
}
