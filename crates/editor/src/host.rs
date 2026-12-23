//! The doors to the outside world. `cs-web` implements this for the browser; tests use a fake one.
use cs_core::res::Raw;

/// A circuit saved in the person's account.
#[derive(Clone, Debug)]
pub struct Saved {
    pub id: String,
    pub name: String,
    pub at: f64,
    /// Contents in the `.csim` format, or a bare document from older versions.
    pub doc: String,
}

/// Whether the engine can take a run.
#[derive(Clone, Debug, PartialEq)]
pub enum Engine {
    Loading,
    Ready,
    Failed(String),
}

pub trait Host {
    /// Milliseconds since 1970.
    fn now_ms(&self) -> f64;
    /// Language of the browser, such as `de-AT`. Only asked on the first visit.
    fn language(&self) -> String {
        "es".into()
    }
    /// Read from this browser's storage.
    fn get(&self, key: &str) -> Option<String>;
    /// Write to this browser's storage. False when it is blocked or full.
    fn set(&self, key: &str, value: &str) -> bool;
    fn engine(&self) -> Engine;
    /// Send a SPICE deck to the engine. The answer arrives later through [`Host::poll`].
    fn run(&self, id: u32, deck: &str);
    /// Next finished run, if there is one.
    fn poll(&self) -> Option<(u32, Raw)>;
    /// Circuits in the account, or None when there is no account to use.
    fn cloud(&self) -> Option<Vec<Saved>>;
    fn cloud_put(&self, id: &str, name: &str, doc: &str);
    fn cloud_delete(&self, id: &str);
}
