//! Lazy Sim core: documents, the part registry, netlists for ngspice and everything computed from the
//! results. No UI and no browser code, so all of it is testable with `cargo test`.
pub mod analysis;
pub mod boolean;
pub mod check;
pub mod compile;
pub mod control;
pub mod doc;
pub mod examples;
pub mod examples_control;
pub mod examples_logic;
pub mod examples_theory;
pub mod export;
pub mod lang;
pub mod parts;
pub mod pen;
pub mod real;
pub mod res;
pub mod route;
pub mod theory;
pub mod util;
pub mod wires;
