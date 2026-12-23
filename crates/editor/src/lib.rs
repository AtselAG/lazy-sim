//! Everything the editor knows and does, without an interface.
//!
//! - [`state`]: the open circuit, its history, the selection and the actions on them.
//! - [`pointer`]: what a press, a drag or a tap on the sheet means.
//! - [`sim`]: when to run the engine and what to do with the answer.
//! - [`instruments`]: measurements and the analyses behind them.
//! - [`study`]: circuit theory, step response and logic minimisation.
//! - [`learn`]: lessons that check each step, and explanations of parts, examples and ideas.
//! - [`file`]: the `.csim` format, shared links and imports.
//! - [`code`]: colours and completion for the program editor.
//!
//! The outside world (engine, storage, account) comes in through the [`host::Host`] trait, so all
//! of this runs in ordinary tests.
pub mod code;
pub mod debug;
pub mod file;
pub mod host;
pub mod instruments;
pub mod keys;
pub mod learn;
pub mod pointer;
pub mod sim;
pub mod state;
pub mod study;
pub mod view;
pub use host::Host;
pub use state::App;
