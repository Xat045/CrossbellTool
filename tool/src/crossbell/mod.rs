//! Trails from Zero / Trails to Azure: decompiling and building (jobs, scena, text, itp, dt, dds) and comparison (compare, checks).
//!
//! Trails from Zero / Trails to Azure: разборка и сборка (jobs, scena, text, itp, dt, dds), Сверка (compare, checks).

#[allow(unused_imports)]
use crate::{leprintln, lformat, lprintln};
#[allow(unused_imports)]
use crate::lang::tr;
pub mod checks;
pub mod compare;
pub mod dds;
pub mod dt;
pub mod ed7save;
pub mod font;
pub mod itp;
pub mod jobs;
pub mod save;
pub mod scena;
pub mod scena_json;
pub mod text;
