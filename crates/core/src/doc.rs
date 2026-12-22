use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
pub type Pt = (i32, i32);
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Part {
    pub id: String,
    #[serde(rename = "type")]
    pub ty: String,
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub rot: u8,
    #[serde(default)]
    pub flip: bool,
    #[serde(default)]
    pub p: BTreeMap<String, Value>,
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub struct Wire {
    #[serde(default)]
    pub id: u32,
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
    /// 0 = follow the theme, 1.. = a colour the person picked
    #[serde(default, skip_serializing_if = "is_zero")]
    pub c: u8,
}
fn is_zero(c: &u8) -> bool {
    *c == 0
}
impl Wire {
    pub fn a(&self) -> Pt {
        (self.x1, self.y1)
    }
    pub fn b(&self) -> Pt {
        (self.x2, self.y2)
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Opts {
    pub win: String,
    pub start: String,
}
impl Default for Opts {
    fn default() -> Self {
        Opts { win: String::new(), start: "rest".into() }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Pin {
    pub id: String,
    pub k: usize,
}
/// A part the person made: a block built from a circuit, or a pasted SPICE model.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Custom {
    pub key: String,
    pub name: String,
    pub kind: String,
    pub pins: Vec<String>,
    pub comps: Vec<Part>,
    pub wires: Vec<Wire>,
    pub code: String,
    pub sub: String,
}
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Doc {
    pub comps: Vec<Part>,
    pub wires: Vec<Wire>,
    pub opts: Opts,
    pub scope: Vec<Pin>,
    pub custom: Vec<Custom>,
}
impl Part {
    pub fn s(&self, k: &str) -> String {
        match self.p.get(k) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Bool(b)) => (if *b { "1" } else { "0" }).into(),
            Some(Value::Number(n)) => n.to_string(),
            _ => String::new(),
        }
    }
    pub fn b(&self, k: &str) -> bool {
        match self.p.get(k) {
            Some(Value::Bool(b)) => *b,
            Some(Value::Number(n)) => n.as_f64() != Some(0.0),
            Some(Value::String(s)) => s == "true" || s == "1",
            _ => false,
        }
    }
    pub fn n(&self, k: &str) -> f64 {
        match self.p.get(k) {
            Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
            Some(Value::String(s)) => crate::util::parse_si(s).unwrap_or(0.0),
            Some(Value::Bool(b)) => *b as u8 as f64,
            _ => 0.0,
        }
    }
    /// absolute value with a floor, for quantities that must stay positive
    pub fn q(&self, k: &str, min: f64) -> f64 {
        self.n(k).abs().max(min)
    }
    pub fn off(&self, x: f32, y: f32) -> (f32, f32) {
        rot(x, if self.flip { -y } else { y }, self.rot)
    }
    pub fn inv(&self, x: f32, y: f32) -> (f32, f32) {
        let q = rot(x, y, 4 - self.rot % 4);
        (q.0, if self.flip { -q.1 } else { q.1 })
    }
}
pub fn rot(mut x: f32, mut y: f32, r: u8) -> (f32, f32) {
    for _ in 0..r % 4 {
        let t = x;
        x = -y;
        y = t;
    }
    (x, y)
}
