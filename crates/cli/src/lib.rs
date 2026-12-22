//! ngspice behind a Node process (tools/ngspice.mjs), for tests and scripts.
use cs_core::{
    compile::Kind,
    doc::Doc,
    parts::Events,
    res::{Raw, Res},
};
use cs_mcu::cosim::{Cosim, Outcome, Step};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};
pub struct Engine {
    _c: Child,
    w: ChildStdin,
    r: BufReader<ChildStdout>,
}
impl Engine {
    pub fn new() -> Engine {
        let js = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/ngspice.mjs");
        let mut c = Command::new("node")
            .arg(js)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("Node 18+ is needed to run ngspice");
        Engine { w: c.stdin.take().unwrap(), r: BufReader::new(c.stdout.take().unwrap()), _c: c }
    }
    /// One deck in, one result out. Protocol: length-prefixed text, then a JSON header line and raw little-endian f64 columns.
    pub fn run(&mut self, deck: &str) -> Raw {
        writeln!(self.w, "{}", serde_json::to_string(deck).unwrap()).unwrap();
        self.w.flush().unwrap();
        let mut l = String::new();
        self.r.read_line(&mut l).unwrap();
        let h: serde_json::Value = serde_json::from_str(&l).unwrap_or_else(|_| panic!("engine said: {l}"));
        let s = |k: &str| {
            h[k].as_array().map_or(vec![], |a| {
                a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect::<Vec<_>>()
            })
        };
        let (names, n, cx) =
            (s("names"), h["n"].as_u64().unwrap_or(0) as usize, h["complex"].as_bool().unwrap_or(false));
        let mut col = || {
            let mut b = vec![0u8; n * 8];
            self.r.read_exact(&mut b).unwrap();
            b.chunks(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect::<Vec<f64>>()
        };
        let re = names.iter().map(|_| col()).collect();
        let im = if cx { names.iter().map(|_| col()).collect() } else { vec![] };
        Raw {
            names,
            re,
            im,
            errors: s("errors"),
            ms: h["ms"].as_f64().unwrap_or(0.0),
            title: h["title"].as_str().unwrap_or("").into(),
        }
    }
    pub fn solve(
        &mut self,
        doc: &Doc,
        kind: Kind,
        end: Option<f64>,
        ev: Events,
        rx: HashMap<String, Vec<(f64, u8)>>,
    ) -> Outcome {
        let mut c = Cosim::new(doc.clone(), kind, end, ev, rx);
        let mut s = c.start();
        loop {
            match s {
                Step::Run(d) => {
                    let r = self.run(&d);
                    s = c.feed(r)
                }
                Step::Done(o) => return *o,
            }
        }
    }
    /// One analysis of any kind, without programs or live changes.
    pub fn ask(&mut self, doc: Doc, kind: Kind) -> Res {
        let o = self.solve(&doc, kind, None, Default::default(), Default::default());
        o.res.unwrap_or_else(|| panic!("{}", o.err))
    }
    pub fn dc(&mut self, doc: &Doc, id: &str, from: f64, to: f64) -> Outcome {
        self.solve(doc, Kind::Dc { id: id.into(), from, to }, None, Default::default(), Default::default())
    }
    pub fn tran(&mut self, doc: &Doc) -> Outcome {
        self.solve(doc, Kind::Tran, None, Events::new(), HashMap::new())
    }
}
impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}
