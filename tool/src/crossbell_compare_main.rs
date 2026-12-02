#![cfg_attr(windows, windows_subsystem = "windows")]
//! CrossbellCompare: English and Russian text of Trails from Zero and Trails to Azure side by side, with search and checks.
//!
//! CrossbellCompare — английский и русский текст Trails from Zero и Trails to Azure рядом, с поиском и «Проверками».

#[allow(unused_imports)]
use crossbell_tool::{leprintln, lformat, lprintln};
#[allow(unused_imports)]
use crossbell_tool::lang::tr;

mod gui_common;
mod extra;
mod crossbell_compare_gui;
mod crossbell_buttons;

fn main() {
	// extra::init(); // проверка данных секретного окна при запуске — отключена, не удалять
	let args: Vec<String> = std::env::args().skip(1).collect();
	if args.len() == 2 && args[0] == "--pack-check" {
		let bad = crossbell_tool::pack::check(args[1].as_ref());
		bad.iter().for_each(|b| println!("{b}"));
		std::process::exit(i32::from(!bad.is_empty()));
	}
	crossbell_compare_gui::run_ed7_main();
}
