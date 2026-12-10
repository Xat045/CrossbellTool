//! Library of CrossbellTool and CrossbellCompare: the crossbell module (game formats, jobs, comparison), pack (the encrypted data.dat), lang (interface language), error_log (run log).
//!
//! Библиотека CrossbellTool и CrossbellCompare: модуль crossbell (форматы игр, задания, сверка), pack (зашифрованный data.dat), lang (язык интерфейса), error_log (журнал запусков).

pub mod crash;
pub mod crossbell;
pub mod error_log;
pub mod pack;
pub mod lang;
pub mod pack_build;
pub mod ttf_glyphs;

#[cfg(not(feature = "dhat-heap"))]
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;
#[cfg(feature = "dhat-heap")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;
