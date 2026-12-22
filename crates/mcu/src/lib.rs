//! Runs the program of a microcontroller part in virtual time.
//!
//! `lex` (tokens and preprocessor) → `comp` (typed tree) → `vm` (execution, pins, time) with `api`
//! (functions a sketch can call) and `objs` (libraries such as Servo). `cosim` alternates the programs
//! with ngspice until both agree. C code that only builds on those functions lives in `prelude/`.
pub mod api;
pub mod comp;
pub mod cosim;
pub mod lex;
pub mod objs;
pub mod vm;
pub use vm::{run, Input, Output};
