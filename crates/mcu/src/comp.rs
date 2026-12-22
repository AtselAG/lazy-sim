//! Parser and type checker. Produces a tree whose variables are memory cells and whose arithmetic already
//! knows its width, so `int` overflows at 16 bits on an AVR and at 32 on an ESP32.
use crate::{
    api::{self, B},
    lex::*,
    objs::{self, Class},
};
use cs_core::{parts::micros::Chip, util::t};
use std::{collections::HashMap, rc::Rc};
#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Void,
    Bool,
    /// Plain `char`: a letter when printed. True = it goes below zero on this chip.
    Char(bool),
    Int(u8, bool),
    Flt,
    Dbl,
    Str,
    Obj(Class),
    Struct(usize),
    Arr(Box<Ty>, usize),
    Ptr(Box<Ty>),
    Ref(Box<Ty>),
    Fun(Rc<Sig>),
}
/// What a pointer to a function gives back and takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Sig {
    pub ret: Ty,
    pub args: Vec<Ty>,
}
/// How a value sits in the chip's memory. Whole numbers and pointers carry their size in bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ck {
    B,
    I(u8, bool),
    F4,
    F8,
    P(u8),
    S,
}
pub fn ck(y: &Ty, ptr: u8) -> Ck {
    match y {
        Ty::Bool => Ck::B,
        Ty::Char(s) => Ck::I(1, *s),
        Ty::Int(k, s) => Ck::I(k / 8, *s),
        Ty::Flt => Ck::F4,
        Ty::Dbl => Ck::F8,
        Ty::Str => Ck::S,
        Ty::Obj(_) => Ck::I(4, true),
        Ty::Void => Ck::I(1, false),
        _ => Ck::P(ptr),
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    I(i64),
    F(f64),
    P(usize),
    S(Rc<str>),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}
/// A hardware register or some of its bits: (register number, shift, width).
pub type Reg = (u16, u8, u8);
pub enum N {
    C(Val),
    Local(usize),
    Global(usize),
    Fld(Box<N>, usize),
    Idx(Box<N>, Box<N>, usize),
    Reg(Reg),
    RegAt(Box<N>, u8),
    /// Some bits of a field: (byte they start in, shift, width, signed).
    Bits(Box<N>, u8, u8, bool),
    Ee(Box<N>), // places
    Load(Box<N>, Ck),
    LdL(usize, Ck),
    LdG(usize, Ck),
    Addr(Box<N>),
    Set(Box<N>, Box<N>, Ck),
    Clear(usize, usize),
    /// An index and the size of its array, to warn when it goes over.
    Within(Box<N>, usize),
    /// A 64-bit unsigned number as a decimal one.
    Wide(Box<N>),
    Copy(Box<N>, Box<N>, usize),
    Conv(Box<N>, Ty),
    /// Text of a value; the last field asks for the way Serial.print writes decimals.
    Fmt(Box<N>, Ty, Option<Box<N>>, bool),
    Bin(Op, Box<N>, Box<N>, Ty),
    PtrAdd(Box<N>, Box<N>, i64),
    PtrSub(Box<N>, Box<N>, i64),
    AndAnd(Box<N>, Box<N>),
    OrOr(Box<N>, Box<N>),
    Not(Box<N>),
    If(Box<N>, Box<N>, Box<N>),
    Seq(Box<N>, Box<N>),
    Op2(Box<N>, Op, Box<N>, Ty, Ty),
    Inc(Box<N>, i64, bool, Ty),
    PtrOp(Box<N>, Box<N>, i64),
    Call(usize, Vec<N>),
    /// A call that gives back a struct, copied to a place of the caller: (call, place, bytes).
    CallS(Box<N>, usize, usize),
    Api(B, Vec<N>),
    Meth(Class, u16, Box<N>, Vec<N>),
    StrM(u16, Box<N>, Vec<N>),
    Concat(Box<N>, Box<N>),
    StrCmp(Op, Box<N>, Box<N>),
    StrAt(Box<N>, Box<N>),
    New(Class, Vec<N>),
    CallP(Box<N>, Vec<N>),
}
pub enum St {
    Ex(N),
    Block(Vec<(u32, St)>),
    If(N, Box<St>, Option<Box<St>>),
    While(N, Box<St>),
    Do(Box<St>, N),
    For(Box<St>, Option<N>, Option<N>, Box<St>),
    Switch(N, Vec<(Option<(i64, i64)>, usize)>, Vec<(u32, St)>),
    Break,
    Cont,
    Ret(Option<N>),
    Once(usize, Box<St>),
    Zero(usize, usize),
    Label(usize),
    Goto(usize),
    Nop,
}
pub struct Func {
    pub name: String,
    pub ret: Ty,
    pub args: Args,
    /// Where each argument goes: (offset, bytes, kind). No kind = a struct, copied.
    pub cells: Vec<(usize, usize, Option<Ck>)>,
    pub size: usize,
    pub body: Option<St>,
    pub line: u32,
    /// The struct a method belongs to, and whether it is its constructor.
    of: Option<(usize, bool)>,
}
pub struct Prog {
    pub funcs: Vec<Func>,
    pub init: Vec<(u32, St)>,
    /// Bytes the starting values need while they are worked out.
    pub room: usize,
    pub data: Vec<u8>,
    /// Bytes of a pointer.
    pub ptr: u8,
    /// Plain char goes below zero.
    pub neg: bool,
    /// Memory for texts given out as char*, and for malloc: (start, bytes).
    pub ring: (usize, usize),
    pub heap: (usize, usize),
    pub notes: Vec<(u32, String)>,
    pub vectors: HashMap<String, usize>,
    pub tasks: bool,
    /// The program's own variables, for the editor to show.
    pub syms: Vec<Sym>,
}
/// Where a variable lives and how to write its value.
pub struct Sym {
    pub name: String,
    /// Function it belongs to, None for a global one.
    pub func: Option<usize>,
    /// A `static` of a function: its place is fixed.
    pub stat: bool,
    pub at: usize,
    pub size: usize,
    /// Lines where it exists: after its declaration, to the end of its block.
    pub from: u32,
    pub to: u32,
    pub show: Show,
    /// It holds a String somewhere.
    pub text: bool,
    ty: Ty,
    deep: usize,
}
pub enum Show {
    Val(Ck),
    Chr(Ck),
    Text(usize),
    Arr(Box<Show>, usize, usize),
    Struct(Vec<(String, usize, Show)>),
    Other(&'static str),
}
#[derive(Clone)]
struct Var {
    ty: Ty,
    at: Place,
    /// Known value of a constant.
    k: Option<Val>,
    ct: bool,
    /// Only announced with `extern`.
    ext: bool,
}
impl Var {
    fn konst(ty: Ty, v: Val) -> Var {
        Var { ty, at: Place::K(v), k: None, ct: true, ext: false }
    }
}
#[derive(Clone)]
enum Place {
    L(usize),
    G(usize),
    K(Val),
}
#[derive(Clone)]
struct Field {
    n: String,
    y: Ty,
    at: usize,
    def: Option<Vec<Tok>>,
    /// (shift, width) of a bit field
    bit: Option<(u8, u8)>,
}
struct Struct {
    name: String,
    f: Vec<Field>,
    size: usize,
    align: usize,
    done: bool,
    union: bool,
    base: Option<usize>,
    hidden: Vec<String>,
}
type Args = Vec<(Ty, String, Option<Vec<Tok>>)>;
pub struct Comp<'a> {
    syms: Vec<Sym>,
    /// Function being compiled.
    cf: Option<usize>,
    tk: Rc<Vec<Tok>>,
    i: usize,
    chip: &'a Chip,
    ib: u8,
    types: HashMap<String, Ty>,
    structs: Vec<Struct>,
    funcs: Vec<Func>,
    by: HashMap<String, Vec<usize>>,
    bodies: Vec<Option<(Rc<Vec<Tok>>, usize)>>,
    globals: HashMap<String, Var>,
    scopes: Vec<HashMap<String, Var>>,
    data: Vec<u8>,
    top: usize,
    size: usize,
    ret: Ty,
    this: Option<usize>,
    /// Blocks around the statement being read, and the labels and jumps of the function.
    path: Vec<usize>,
    blocks: usize,
    labels: HashMap<String, usize>,
    marks: HashMap<usize, Vec<usize>>,
    jumps: Vec<(String, Vec<usize>, u32)>,
    heap: bool,
    ram: (usize, usize, u32),
    notes: Vec<(u32, String)>,
    vectors: HashMap<String, usize>,
    strs: HashMap<String, usize>,
    depth: usize,
    tasks: bool,
}
type E = (N, Ty);
fn b(n: N) -> Box<N> {
    Box::new(n)
}
impl Ty {
    fn num(&self) -> bool {
        matches!(self, Ty::Bool | Ty::Char(_) | Ty::Int(..) | Ty::Flt | Ty::Dbl)
    }
    fn whole(&self) -> bool {
        matches!(self, Ty::Bool | Ty::Char(_) | Ty::Int(..))
    }
    fn byte(&self) -> bool {
        matches!(self, Ty::Char(_) | Ty::Int(8, _))
    }
    fn is_fun(&self) -> bool {
        matches!(self, Ty::Fun(_))
    }
}
/// Wrap a whole number to its type.
pub fn wrap(v: i64, bits: u8, signed: bool) -> i64 {
    match (bits, signed) {
        (64, _) => v,
        (n, true) => (v << (64 - n)) >> (64 - n),
        (n, false) => v & ((1i64 << n) - 1),
    }
}
impl<'a> Comp<'a> {
    pub fn build(chip: &'a Chip, code: &str) -> Res<Prog> {
        let mut pre = Pre::default();
        Self::build2(chip, code, &mut pre).map_err(|mut e| {
            // an error in a line that uses a macro with a stray ; or = comes from the macro
            let l = code.lines().nth((e.line as usize).wrapping_sub(1)).unwrap_or("");
            let has = |n: &str| l.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|w| w == n);
            if let Some((n, at, o)) = pre.odd.iter().find(|o| o.1 != e.line && has(&o.0)) {
                e.msg = format!(
                    "{} #define {n} {} {at} {} {o}",
                    t("Al", "Remove from"),
                    t("de la línea", "on line"),
                    t("le sobra", "the extra")
                );
                e.line = *at
            }
            e
        })
    }
    fn build2(chip: &'a Chip, code: &str, pre: &mut Pre) -> Res<Prog> {
        let up = chip.id.to_uppercase();
        for m in [up.as_str(), "ARDUINO", crate::vm::core_macro(chip)] {
            pre.define(m, "1")
        }
        for (id, m) in [
            ("esp32s3", "CONFIG_IDF_TARGET_ESP32S3"),
            ("esp32c3", "CONFIG_IDF_TARGET_ESP32C3"),
            ("esp32", "CONFIG_IDF_TARGET_ESP32"),
            ("stm32f411", "STM32F4"),
            ("stm32f103", "STM32F1"),
            ("atmega2560", "__AVR_ATmega2560__"),
            ("atmega328p", "__AVR_ATmega328P__"),
            ("attiny85", "__AVR_ATtiny85__"),
            ("atmega32", "__AVR_ATmega32__"),
            ("atmega16", "__AVR_ATmega16__"),
        ] {
            if id == chip.id {
                pre.define(m, "1")
            }
        }
        if chip.core == "avr" {
            pre.define("F_CPU", &format!("{}UL", chip.mhz * 1e6))
        }
        pre.define("CS_TICK", if code.contains("app_main") { "10" } else { "1" });
        let mut src = String::from(include_str!("prelude/common.h"));
        src.push_str(match chip.core {
            "stm32" if chip.id == "stm32f411" => {
                concat!(include_str!("prelude/stm32f4.h"), include_str!("prelude/stm32.h"))
            }
            "stm32" => concat!(include_str!("prelude/stm32f1.h"), include_str!("prelude/stm32.h")),
            "rp2040" => include_str!("prelude/pico.h"),
            "esp32" | "esp8266" => include_str!("prelude/esp.h"),
            "pic" => include_str!("prelude/pic.h"),
            _ => include_str!("prelude/avr.h"),
        });
        if ["MPU6050", "BMP280", "RTClib"].iter().any(|l| code.contains(l)) {
            src.push_str(include_str!("prelude/i2c_libs.h"))
        }
        let prelude = pre.run(&src, false)?;
        let user = pre.run(code, true)?;
        // the program's own functions and names win over library ones
        let mut c = Comp {
            tk: Rc::new(vec![]),
            i: 0,
            chip,
            ib: chip.int_bits as u8,
            types: HashMap::new(),
            structs: vec![],
            funcs: vec![],
            by: HashMap::new(),
            bodies: vec![],
            globals: HashMap::new(),
            scopes: vec![],
            data: vec![0; 8],
            top: 0,
            size: 0,
            ret: Ty::Void,
            this: None,
            path: vec![],
            blocks: 0,
            labels: HashMap::new(),
            marks: HashMap::new(),
            jumps: vec![],
            heap: false,
            ram: (0, 0, 0),
            notes: vec![],
            vectors: HashMap::new(),
            strs: HashMap::new(),
            depth: 0,
            tasks: false,
            syms: vec![],
            cf: None,
        };
        let u = |bits, s| Ty::Int(bits, s);
        let near = c.ib;
        for (n, ty) in [
            ("uint8_t", u(8, false)),
            ("byte", u(8, false)),
            ("u8", u(8, false)),
            ("int8_t", u(8, true)),
            ("uint16_t", u(16, false)),
            ("word", u(16, false)),
            ("u16", u(16, false)),
            ("int16_t", u(16, true)),
            ("uint32_t", u(32, false)),
            ("u32", u(32, false)),
            ("int32_t", u(32, true)),
            ("uint64_t", u(64, false)),
            ("int64_t", u(64, true)),
            ("size_t", u(if c.ib == 16 { 16 } else { 32 }, false)),
            ("boolean", Ty::Bool),
            ("String", Ty::Str),
            ("uint", u(32, false)),
            ("uint_fast8_t", u(8, false)),
            ("uint_least8_t", u(8, false)),
            ("uint_fast16_t", u(near, false)),
            ("uint_fast32_t", u(32, false)),
            ("int_fast8_t", u(8, true)),
            ("int_fast16_t", u(near, true)),
            ("uintptr_t", u(near, false)),
            ("intptr_t", u(near, true)),
            ("ptrdiff_t", u(near, true)),
            ("ssize_t", u(near, true)),
            ("__FlashStringHelper", Ty::Char(chip.core == "avr")),
        ] {
            c.types.insert(n.into(), ty);
        }
        for (n, v) in &chip.consts {
            c.globals.insert(n.clone(), Var::konst(u(c.ib, true), Val::I(*v)));
        }
        for (n, v) in crate::vm::reg_consts(chip) {
            let y = if chip.core == "stm32" { u(32, false) } else { u(c.ib, true) };
            c.globals.insert(n, Var::konst(y, Val::I(v)));
        }
        for (n, v) in api::CONSTS {
            let y = u(if *v > 32767 { 32 } else { c.ib }, true);
            c.globals.insert((*n).into(), Var::konst(y, Val::I(*v)));
        }
        let m = |bits: u8| (1i64 << (bits - 1)) - 1;
        for (n, v, y) in [
            ("INT_MAX", m(near), u(near, true)),
            ("INT_MIN", -m(near) - 1, u(near, true)),
            ("UINT_MAX", 2 * m(near) + 1, u(near, false)),
            ("LONG_MAX", m(32), u(32, true)),
            ("LONG_MIN", -m(32) - 1, u(32, true)),
            ("ULONG_MAX", 2 * m(32) + 1, u(32, false)),
            ("SHRT_MAX", 32767, u(near, true)),
            ("SHRT_MIN", -32768, u(near, true)),
            ("CHAR_BIT", 8, u(near, true)),
            ("CHAR_MAX", if c.neg() { 127 } else { 255 }, u(near, true)),
            ("CHAR_MIN", if c.neg() { -128 } else { 0 }, u(near, true)),
            ("INT8_MAX", 127, u(near, true)),
            ("INT8_MIN", -128, u(near, true)),
            ("UINT8_MAX", 255, u(near, true)),
            ("INT16_MAX", 32767, u(near, true)),
            ("INT16_MIN", -32768, u(near, true)),
            ("UINT16_MAX", 65535, u(near, near == 32)),
            ("INT32_MAX", m(32), u(32, true)),
            ("INT32_MIN", -m(32) - 1, u(32, true)),
            ("UINT32_MAX", 2 * m(32) + 1, u(32, false)),
            ("INT64_MAX", i64::MAX, u(64, true)),
            ("INT64_MIN", i64::MIN, u(64, true)),
            ("UINT64_MAX", -1, u(64, false)),
        ] {
            c.globals.insert(n.into(), Var::konst(y, Val::I(v)));
        }
        for (n, v) in [
            ("PI", std::f64::consts::PI),
            ("TWO_PI", std::f64::consts::TAU),
            ("HALF_PI", std::f64::consts::FRAC_PI_2),
            ("M_PI", std::f64::consts::PI),
            ("EULER", std::f64::consts::E),
            ("DEG_TO_RAD", std::f64::consts::PI / 180.0),
            ("RAD_TO_DEG", 180.0 / std::f64::consts::PI),
            ("NAN", f64::NAN),
            ("INFINITY", f64::INFINITY),
        ] {
            let y = c.dbl();
            let v = cast(Val::F(v), &y);
            c.globals.insert(n.into(), Var::konst(y, v));
        }
        let mut init = vec![];
        for (n, k) in objs::SINGLETONS {
            let y = Ty::Obj(*k);
            let a = c.galloc(&y);
            init.push((0, St::Ex(c.set(N::Global(a), N::New(*k, vec![]), &y))));
            c.globals.insert((*n).into(), Var { ty: y, at: Place::G(a), k: None, ct: false, ext: false });
        }
        for src in [Rc::new(prelude), Rc::new(user)] {
            c.ram = (0, c.data.len(), 0);
            c.tk = src;
            c.i = 0;
            init.extend(c.top_level()?)
        }
        let room = c.size;
        let mut f = 0;
        while f < c.funcs.len() {
            if let Some((tk, at)) = c.bodies[f].take() {
                c.tk = tk;
                c.i = at;
                c.function_body(f)?
            }
            f += 1
        }
        c.includes(&pre.asked);
        let at = |c: &Comp, n: &str| {
            c.by.get(n).and_then(|v| v.first()).map(|f| c.funcs[*f].line).filter(|l| *l > 0)
        };
        if let (Some(l), None) = (at(&c, "setup"), at(&c, "loop")) {
            c.hint(
                l,
                t(
                    "falta la función loop(); Arduino no compila sin ella, aunque esté vacía",
                    "there is no loop() function; Arduino will not build without it, even an empty one",
                )
                .into(),
            )
        }
        let ram = [
            ("atmega328p", 2048),
            ("atmega2560", 8192),
            ("atmega32", 2048),
            ("atmega16", 1024),
            ("attiny85", 512),
            ("pic16f877a", 368),
            ("pic16f887", 368),
            ("pic16f628a", 224),
            ("pic18f4550", 2048),
        ];
        if let Some((_, k)) = ram.iter().find(|r| r.0 == chip.id && r.1 < c.ram.0) {
            let l = c.ram.2;
            c.hint(
                l,
                format!(
                    "{} {} bytes {} {k}",
                    t("las variables globales ocupan", "global variables take"),
                    c.ram.0,
                    t("y este chip solo tiene", "and this chip only has")
                ),
            )
        }
        let ptr = c.ptr();
        let mut region = |n: usize| {
            let a = c.data.len();
            c.data.resize(a + n, 0);
            (a, n)
        };
        let ring = region(if ptr == 2 { 512 } else { 4096 });
        let heap = if c.heap { region(if ptr == 2 { 1536 } else { 65536 }) } else { (0, 0) };
        while c.data.len() % 8 != 0 {
            c.data.push(0)
        }
        if ptr == 2 && c.data.len() > 60_000 {
            return bad(
                c.ram.2,
                t(
                    "Las variables no caben en la memoria del chip",
                    "The variables do not fit in the chip's memory",
                ),
            );
        }
        let mut syms = std::mem::take(&mut c.syms);
        for s in &mut syms {
            s.size = c.size_of(&s.ty);
            s.show = c.shape(&s.ty, &mut s.text)
        }
        let neg = c.neg();
        c.notes.sort_by_key(|n| n.0);
        Ok(Prog {
            funcs: c.funcs,
            init,
            room,
            data: c.data,
            ptr,
            neg,
            ring,
            heap,
            notes: c.notes,
            vectors: c.vectors,
            tasks: c.tasks,
            syms,
        })
    }
    fn function_body(&mut self, f: usize) -> Res<()> {
        self.scopes = vec![HashMap::new()];
        self.cf = Some(f);
        self.top = 0;
        self.size = 0;
        self.ret = self.funcs[f].ret.clone();
        self.path = vec![0];
        self.blocks = 0;
        self.labels.clear();
        self.marks.clear();
        self.jumps.clear();
        let of = self.funcs[f].of;
        self.this = of.map(|x| x.0);
        for (ty, n, _) in self.funcs[f].args.clone() {
            let at = self.alloc(&ty);
            let k = if matches!(ty, Ty::Struct(_)) { None } else { Some(self.ck(&ty)) };
            let sz = self.size_of(&ty);
            self.funcs[f].cells.push((at, sz, k));
            self.note_sym(&n, &ty, &Place::L(at), false);
            self.scopes[0].insert(n, Var { ty, at: Place::L(at), k: None, ct: false, ext: false });
        }
        let l = self.funcs[f].line;
        let mut first = vec![];
        if let Some((s, true)) = of {
            self.inits(s, l, &mut first)?
        }
        let s = self.block()?;
        for (n, path, l) in std::mem::take(&mut self.jumps) {
            let id = self.labels[&n];
            match self.marks.get(&id) {
                None => return bad(l, format!("{} {n}:", t("goto: no existe la etiqueta", "goto: there is no label"))),
                Some(p) if !path.starts_with(p) => {
                    return bad(
                        l,
                        format!(
                            "goto {n}: {}",
                            t(
                                "la etiqueta está dentro de otro bloque; aquí solo se puede saltar al mismo bloque o a uno de afuera",
                                "the label is inside another block; jumps only reach the same block or an outer one"
                            )
                        ),
                    )
                }
                _ => {}
            }
        }
        if self.ret != Ty::Void && !matches!(self.funcs[f].name.as_str(), "main") && !ends(&s) {
            self.hint(
                l,
                format!(
                    "{}() {}",
                    self.funcs[f].name,
                    t(
                        "puede terminar sin return; el valor que regresa sería cualquiera",
                        "can end without a return; its result would be anything"
                    )
                ),
            )
        }
        self.funcs[f].body = Some(if first.is_empty() {
            s
        } else {
            first.push((l, s));
            St::Block(first)
        });
        self.funcs[f].size = self.size.next_multiple_of(8);
        Ok(())
    }
    /// Remark for the person that does not stop the program.
    fn hint(&mut self, l: u32, s: String) {
        if l > 0 && self.notes.len() < 12 && !self.notes.iter().any(|x| x.0 == l && x.1 == s) {
            self.notes.push((l, s))
        }
    }
    fn includes(&mut self, asked: &[(String, u32)]) {
        const KNOWN: &[&str] = &[
            "Arduino",
            "Wire",
            "SPI",
            "EEPROM",
            "Servo",
            "ESP32Servo",
            "Stepper",
            "AccelStepper",
            "LiquidCrystal",
            "LiquidCrystal_I2C",
            "Adafruit_GFX",
            "Adafruit_SSD1306",
            "Adafruit_NeoPixel",
            "Adafruit_Sensor",
            "DHT",
            "DHT_U",
            "Keypad",
            "SoftwareSerial",
            "HardwareSerial",
            "stdio",
            "stdlib",
            "string",
            "stdint",
            "stdbool",
            "math",
            "ctype",
            "limits",
            "float",
            "stddef",
            "time",
            "inttypes",
            "cstdio",
            "cstdlib",
            "cstring",
            "cmath",
            "cstdint",
            "iostream",
            "assert",
            "stdarg",
            "errno",
            "strings",
            "algorithm",
            "xc",
            "htc",
            "pic16f877a",
            "pic16f887",
            "pic16f628a",
            "pic18f4550",
            "p18f4550",
            "main",
            "sdkconfig",
            "esp_log",
            "esp_timer",
            "esp_system",
            "esp_err",
            "esp32-hal-ledc",
            "esp32-hal-timer",
            "avr/io",
            "avr/interrupt",
            "avr/pgmspace",
            "avr/eeprom",
            "avr/wdt",
            "avr/sleep",
            "avr/power",
            "util/delay",
            "util/atomic",
            "Fonts/FreeSans9pt7b",
            "gfxfont",
            "conio",
            "pic",
            "Adafruit_MPU6050",
            "Adafruit_Sensor",
            "Adafruit_BMP280",
            "MPU6050",
            "I2Cdev",
            "RTClib",
        ];
        for (h, l) in asked {
            let n = h.trim_end_matches(".hpp").trim_end_matches(".h");
            let dir = [
                "freertos/",
                "driver/",
                "hardware/",
                "pico/",
                "soc/",
                "rom/",
                "stm32",
                "STM32",
                "cmsis",
                "esp_adc",
            ];
            if n.is_empty()
                || KNOWN.contains(&n)
                || dir.iter().any(|d| n.starts_with(d))
                || api::missing(n).is_some()
            {
                continue;
            }
            self.hint(
                *l,
                format!(
                    "{h}: {}",
                    t(
                        "el simulador no conoce esa librería; lo que venga de ella no va a existir",
                        "the simulator does not know that library; nothing that comes from it will exist"
                    )
                ),
            )
        }
    }
    // ---- this chip's sizes ----
    fn neg(&self) -> bool {
        self.chip.core == "avr"
    }
    fn ch(&self) -> Ty {
        Ty::Char(self.neg())
    }
    fn dbl(&self) -> Ty {
        if self.ib == 16 {
            Ty::Flt
        } else {
            Ty::Dbl
        }
    }
    fn ptr(&self) -> u8 {
        self.ib / 8
    }
    fn ck(&self, y: &Ty) -> Ck {
        ck(y, self.ptr())
    }
    fn set(&self, p: N, v: N, y: &Ty) -> N {
        N::Set(b(p), b(v), self.ck(y))
    }
    // ---- tokens ----
    fn k(&self) -> &K {
        self.tk.get(self.i).map_or(&K::End, |t| &t.k)
    }
    fn at(&self, n: usize) -> &K {
        self.tk.get(self.i + n).map_or(&K::End, |t| &t.k)
    }
    fn line(&self) -> u32 {
        self.tk.get(self.i).or(self.tk.last()).map_or(0, |t| t.line)
    }
    fn prev_line(&self) -> u32 {
        if self.i > 0 {
            self.tk.get(self.i - 1).map_or(0, |t| t.line)
        } else {
            self.line()
        }
    }
    fn is(&self, o: &str) -> bool {
        matches!(self.k(), K::Op(x) if *x == o)
    }
    fn eat(&mut self, o: &str) -> bool {
        if self.is(o) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn word(&self) -> &str {
        if let K::Id(s) = self.k() {
            s
        } else {
            ""
        }
    }
    fn eatw(&mut self, w: &str) -> bool {
        if self.word() == w {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn shown(&self) -> String {
        match self.k() {
            K::Id(s) => s.clone(),
            K::Int(v, ..) => v.to_string(),
            K::Flt(v) => v.to_string(),
            K::Str(s) => format!("\"{s}\""),
            K::Chr(c) => format!("'{}'", *c as char),
            K::Op(o) => o.to_string(),
            K::End => t("el final del programa", "the end of the program").into(),
        }
    }
    fn need(&mut self, o: &str) -> Res<()> {
        if self.eat(o) {
            return Ok(());
        }
        let l = if matches!(o, ";" | ")" | "}" | "]") { self.prev_line() } else { self.line() };
        bad(l, format!("{} {o} {} {}", t("Falta", "Missing"), t("antes de", "before"), self.shown()))
    }
    fn name(&mut self) -> Res<String> {
        if let K::Id(s) = self.k() {
            let s = s.clone();
            self.i += 1;
            Ok(s)
        } else {
            bad(
                self.line(),
                format!("{} {}", t("Aquí va un nombre, no", "A name goes here, not"), self.shown()),
            )
        }
    }
    fn skip_group(&mut self) -> Res<()> {
        let mut open: Vec<(&'static str, u32)> = vec![];
        let mut next = None;
        loop {
            let l = self.line();
            match self.k() {
                K::Op(o @ ("(" | "[" | "{")) => open.push((*o, l)),
                K::Op(c @ (")" | "]" | "}")) => {
                    let Some((o, at)) = open.pop() else {
                        return bad(l, format!("{} {c}", t("Sobra", "Extra")));
                    };
                    let want = pair(o);
                    if want != *c {
                        return bad(
                            at,
                            format!("{o} {} {want}", t("nunca se cierra: falta", "is never closed: missing")),
                        );
                    }
                    if open.is_empty() {
                        self.i += 1;
                        return Ok(());
                    }
                }
                K::Id(n) if n == "void" && next.is_none() && open.len() == 1 => {
                    if let (K::Id(f), K::Op("(")) = (self.at(1), self.at(2)) {
                        next = Some((f.clone(), l))
                    }
                }
                K::End => {
                    let (o, at) = open.pop().unwrap_or(("{", l));
                    let near = next.map_or(String::new(), |(f, l)| {
                        format!(
                            ". {} void {f}(), {} {l}?",
                            t("¿Va antes de", "Does it go before"),
                            t("línea", "line")
                        )
                    });
                    return bad(
                        at,
                        format!(
                            "{o} {} {}{near}",
                            t("nunca se cierra: falta", "is never closed: missing"),
                            pair(o)
                        ),
                    );
                }
                _ => {}
            }
            self.i += 1
        }
    }
    // ---- types ----
    fn size_of(&self, y: &Ty) -> usize {
        match y {
            Ty::Arr(e, n) => self.size_of(e) * n,
            Ty::Struct(s) => self.structs[*s].size,
            Ty::Void => 0,
            Ty::Bool | Ty::Char(_) => 1,
            Ty::Int(k, _) => *k as usize / 8,
            Ty::Flt | Ty::Obj(_) => 4,
            Ty::Dbl => 8,
            Ty::Ptr(_) | Ty::Fun(_) | Ty::Ref(_) => self.ptr() as usize,
            Ty::Str if self.ib == 16 => 6,
            Ty::Str => 16,
        }
    }
    /// Bytes to step over an element, never 0.
    fn step(&self, y: &Ty) -> usize {
        self.size_of(y).max(1)
    }
    fn align_of(&self, y: &Ty) -> usize {
        match y {
            _ if self.ib == 16 => 1,
            Ty::Arr(e, _) => self.align_of(e),
            Ty::Struct(s) => self.structs[*s].align,
            Ty::Str => 4,
            y => self.step(y),
        }
    }
    fn is_type(&self) -> bool {
        match self.k() {
            K::Id(s) => {
                matches!(
                    s.as_str(),
                    "void"
                        | "bool"
                        | "_Bool"
                        | "char"
                        | "short"
                        | "int"
                        | "long"
                        | "float"
                        | "double"
                        | "unsigned"
                        | "signed"
                        | "const"
                        | "static"
                        | "volatile"
                        | "extern"
                        | "inline"
                        | "register"
                        | "constexpr"
                        | "auto"
                        | "struct"
                        | "class"
                        | "enum"
                        | "union"
                        | "PROGMEM"
                        | "IRAM_ATTR"
                        | "ICACHE_RAM_ATTR"
                        | "__bit"
                ) || (s == "bit" && self.chip.core == "pic")
                    || ((self.types.contains_key(s) || objs::class(s).is_some()) && self.lookup(s).is_none())
            }
            _ => false,
        }
    }
    fn lookup(&self, n: &str) -> Option<&Var> {
        self.scopes.iter().rev().find_map(|s| s.get(n)).or_else(|| self.globals.get(n))
    }
    /// (type, is static, is const). `auto` comes back as Void with the flag in the last field.
    fn spec(&mut self) -> Res<(Ty, bool, bool, bool)> {
        let (mut st, mut ct, mut un, mut sg, mut long, mut short) = (false, false, false, false, 0, false);
        let mut base: Option<Ty> = None;
        let mut auto = false;
        let l = self.line();
        loop {
            let w = self.word().to_string();
            match w.as_str() {
                "static" => st = true,
                "const" | "constexpr" => ct = true,
                "volatile" | "extern" | "inline" | "register" | "PROGMEM" | "IRAM_ATTR"
                | "ICACHE_RAM_ATTR" => {}
                "unsigned" => un = true,
                "signed" => sg = true,
                "long" => long += 1,
                "short" => short = true,
                "auto" => auto = true,
                "int" => {
                    if base.is_none() {
                        base = Some(Ty::Int(self.ib, true))
                    }
                }
                "char" => base = Some(self.ch()),
                "void" => base = Some(Ty::Void),
                "bit" if self.chip.core != "pic" => break,
                "bool" | "_Bool" | "bit" | "__bit" => base = Some(Ty::Bool),
                "float" => base = Some(Ty::Flt),
                "double" => base = Some(self.dbl()),
                "struct" | "union" | "class" => {
                    self.i += 1;
                    base = Some(self.structure(&w)?);
                    continue;
                }
                "enum" => {
                    self.i += 1;
                    base = Some(self.enumeration()?);
                    continue;
                }
                "" => break,
                _ => {
                    if base.is_some() || un || sg || long > 0 || short || auto {
                        break;
                    }
                    if let Some(y) = self.types.get(&w) {
                        base = Some(y.clone())
                    } else if let Some(c) = objs::class(&w) {
                        base = Some(Ty::Obj(c))
                    } else {
                        break;
                    }
                }
            }
            self.i += 1
        }
        let ty = if auto {
            Ty::Void
        } else if long > 0 || short || un || sg {
            match &base {
                Some(y @ (Ty::Dbl | Ty::Flt)) => y.clone(),
                Some(Ty::Char(_)) => Ty::Int(8, !un),
                _ => Ty::Int(
                    if long > 1 {
                        64
                    } else if long == 1 {
                        32
                    } else if short {
                        16
                    } else {
                        self.ib
                    },
                    !un,
                ),
            }
        } else if let Some(x) = base {
            x
        } else if ct || st {
            Ty::Int(self.ib, true)
        } else {
            return bad(l, format!("{} {}", t("No conozco el tipo", "Unknown type"), self.shown()));
        };
        Ok((ty, st, ct, auto))
    }
    /// Body of a struct, union or class, after that word.
    fn structure(&mut self, kind: &str) -> Res<Ty> {
        let name = if self.is("{") { format!("#{}", self.structs.len()) } else { self.name()? };
        let known = match self.types.get(&name) {
            Some(Ty::Struct(s)) => Some(*s),
            Some(y) if !self.is("{") => return Ok(y.clone()),
            _ => None,
        };
        let body = self.is("{") || self.is(":");
        if let Some(s) = known.filter(|s| !body || self.structs[*s].done) {
            if body {
                while !self.is("{") {
                    self.i += 1
                }
                self.skip_group()?
            }
            return Ok(Ty::Struct(s));
        }
        let id = known.unwrap_or(self.structs.len());
        if known.is_none() {
            self.structs.push(Struct {
                name: name.clone(),
                f: vec![],
                size: 0,
                align: 1,
                done: false,
                union: kind == "union",
                base: None,
                hidden: vec![],
            });
            self.types.insert(name.clone(), Ty::Struct(id));
        }
        if !body {
            return Ok(Ty::Struct(id));
        }
        if self.eat(":") {
            if matches!(self.word(), "public" | "private" | "protected") {
                self.i += 1
            }
            let l = self.line();
            let n = self.name()?;
            let Some(Ty::Struct(p)) = self.types.get(&n).cloned() else {
                return bad(l, format!("{} {n}", t("No existe la clase", "There is no class")));
            };
            let q = &self.structs[p];
            let (f, size, align) = (q.f.clone(), q.size, q.align);
            let s = &mut self.structs[id];
            s.f = f;
            s.size = size;
            s.align = align;
            s.base = Some(p);
            if self.is(",") {
                return bad(
                    l,
                    t("Solo se puede heredar de una clase", "A class can only have one base here"),
                );
            }
        }
        self.need("{")?;
        self.structs[id].done = true;
        let mut hide = kind == "class";
        // next free bit
        let mut at = self.structs[id].size * 8;
        while !self.eat("}") {
            let l = self.line();
            if self.eat(";") {
                continue;
            }
            if matches!(self.word(), "public" | "private" | "protected") && matches!(self.at(1), K::Op(":")) {
                hide = self.word() != "public";
                self.i += 2;
                continue;
            }
            if self.eat("~") {
                // nothing is ever destroyed here
                self.i += 1;
                self.skip_group()?;
                if self.is("{") {
                    self.skip_group()?
                }
                continue;
            }
            if matches!(self.word(), "virtual" | "operator" | "friend" | "template") {
                return bad(
                    l,
                    format!(
                        "{} {}",
                        self.word(),
                        t("no está soportado dentro de una clase", "is not supported inside a class")
                    ),
                );
            }
            self.eatw("explicit");
            if self.word() == name && matches!(self.at(1), K::Op("(")) {
                self.i += 1;
                self.method(id, name.clone(), Ty::Void, l, hide)?;
                continue;
            }
            if !self.is_type() {
                return bad(
                    l,
                    if matches!(self.k(), K::End) {
                        format!("{} {name} {}", t("A", "Missing } in"), t("le falta su }", "here"))
                    } else {
                        format!(
                            "{} {}",
                            t("Aquí va un campo o un método, no", "A field or method goes here, not"),
                            self.shown()
                        )
                    },
                );
            }
            let (y, st, ct, _) = self.spec()?;
            if self.eat(";") {
                // an unnamed struct or union lends its fields
                if let Ty::Struct(s) = &y {
                    if self.structs[*s].name.starts_with('#') {
                        let (al, sz) = (self.align_of(&y), self.size_of(&y));
                        let o = self.room(id, &mut at, sz, al);
                        for mut f in self.structs[*s].f.clone() {
                            f.at += o;
                            self.structs[id].f.push(f)
                        }
                    }
                }
                continue;
            }
            loop {
                if self.word() == "operator" {
                    return bad(
                        l,
                        t(
                            "Los operadores propios no están soportados; usa un método",
                            "Custom operators are not supported; use a method",
                        ),
                    );
                }
                let (y, n) = self.declarator(y.clone())?;
                if self.is("(") {
                    if st {
                        return bad(
                            l,
                            t(
                                "Los métodos static no están soportados; usa una función",
                                "Static methods are not supported; use a function",
                            ),
                        );
                    }
                    self.method(id, n, y, l, hide)?;
                    break;
                }
                if st && !ct {
                    return bad(
                        l,
                        t(
                            "Los campos static no están soportados; usa una variable global",
                            "Static fields are not supported; use a global variable",
                        ),
                    );
                }
                if n.is_empty() && !self.is(":") {
                    return bad(
                        l,
                        format!(
                            "{} {}",
                            t("Falta el nombre del campo antes de", "The field name is missing before"),
                            self.shown()
                        ),
                    );
                }
                if matches!(y, Ty::Struct(s) if !self.structs[s].done || s == id) {
                    return bad(
                        l,
                        format!(
                            "{n}: {}",
                            t(
                                "un struct no puede llevarse a sí mismo; usa un apuntador (*)",
                                "a struct cannot hold itself; use a pointer (*)"
                            )
                        ),
                    );
                }
                if self.eat(":") {
                    let l = self.line();
                    let (e, _) = self.cond()?;
                    let w = self.konst(&e, l)?;
                    let full = self.size_of(&y) * 8;
                    if !y.whole() || w < 0 || w as usize > full {
                        return bad(
                            l,
                            t(
                                "Ese número de bits no cabe en el tipo",
                                "That many bits do not fit in the type",
                            ),
                        );
                    }
                    let w = w as usize;
                    let unit = self.align_of(&y) * 8;
                    if self.structs[id].union {
                        at = 0
                    } else if w == 0 || unit > 8 && at / full != (at + w - 1) / full {
                        at = at.next_multiple_of(full.max(8))
                    }
                    if w > 0 {
                        let bit = Some(((at % 8) as u8, w as u8));
                        let s = &mut self.structs[id];
                        s.align = s.align.max(unit / 8);
                        if !n.is_empty() {
                            s.f.push(Field { n: n.clone(), y: y.clone(), at: at / 8, def: None, bit })
                        }
                        at += w;
                        s.size = s.size.max(at.div_ceil(8))
                    }
                } else {
                    let (al, sz) = (self.align_of(&y), self.size_of(&y));
                    let o = self.room(id, &mut at, sz, al);
                    let mut def = None;
                    if self.is("=") || self.is("{") {
                        self.eat("=");
                        let a = self.i;
                        let mut d = 0;
                        while !(d == 0 && (self.is(";") || self.is(","))) {
                            match self.k() {
                                K::Op("(") | K::Op("{") | K::Op("[") => d += 1,
                                K::Op(")") | K::Op("}") | K::Op("]") => d -= 1,
                                K::End => break,
                                _ => {}
                            }
                            self.i += 1
                        }
                        def = Some(self.tk[a..self.i].to_vec())
                    }
                    self.structs[id].f.push(Field { n: n.clone(), y, at: o, def, bit: None })
                }
                if hide {
                    self.structs[id].hidden.push(n)
                }
                if !self.eat(",") {
                    self.need(";")?;
                    break;
                }
            }
        }
        let s = &mut self.structs[id];
        s.size = s.size.max(1).next_multiple_of(s.align);
        Ok(Ty::Struct(id))
    }
    /// Take room for a field of a struct: its first byte.
    fn room(&mut self, id: usize, at: &mut usize, sz: usize, al: usize) -> usize {
        let s = &mut self.structs[id];
        s.align = s.align.max(al);
        let o = if s.union { 0 } else { at.div_ceil(8).next_multiple_of(al) };
        s.size = s.size.max(o + sz);
        *at = (o + sz) * 8;
        o
    }
    /// A method: its values, and its body if it is here. Stops after it.
    fn method(&mut self, id: usize, n: String, ret: Ty, l: u32, hide: bool) -> Res<()> {
        let mut args = self.params()?;
        args.insert(0, (Ty::Ptr(Box::new(Ty::Struct(id))), "this".into(), None));
        while matches!(self.word(), "const" | "override" | "final" | "noexcept") {
            self.i += 1
        }
        let s = &self.structs[id].name;
        let ctor = *s == n;
        let key = format!("{s}::{n}");
        if hide {
            self.structs[id].hidden.push(n)
        }
        if self.eat("=") {
            self.i += 1; // default or delete
        }
        if self.eat(";") {
            let f = self.function(key, ret, args, l, false);
            self.funcs[f].of = Some((id, ctor));
            return Ok(());
        }
        let at = self.i;
        self.to_body(&key)?;
        self.skip_group()?;
        let f = self.function(key, ret, args, l, true);
        self.funcs[f].of = Some((id, ctor));
        self.bodies[f] = Some((self.tk.clone(), at));
        Ok(())
    }
    /// Go to the { of a function, over the `: field(value)` list of a constructor.
    fn to_body(&mut self, n: &str) -> Res<()> {
        if self.eat(":") {
            loop {
                self.name()?;
                self.skip_group()?;
                if !self.eat(",") {
                    break;
                }
            }
        }
        if !self.is("{") {
            return bad(self.line(), format!("{} {n}()", t("Falta { después de", "Missing { after")));
        }
        Ok(())
    }
    /// What a constructor does before its body: base class and fields.
    fn inits(&mut self, s: usize, l: u32, o: &mut Vec<(u32, St)>) -> Res<()> {
        let mut v = vec![];
        let this = |c: &Self| N::Idx(b(N::LdL(0, Ck::P(c.ptr()))), b(N::C(Val::I(0))), 0);
        let mut base = self.structs[s].base;
        if self.eat(":") {
            loop {
                let l = self.line();
                let n = self.name()?;
                let end = if self.eat("{") {
                    "}"
                } else {
                    self.need("(")?;
                    ")"
                };
                if base.map_or(false, |p| self.structs[p].name == n) {
                    let a = self.args(end)?;
                    let e = self.construct(base.unwrap(), this(self), a, l)?;
                    v.insert(0, St::Ex(e));
                    base = None
                } else {
                    let Some(f) = self.structs[s].f.iter().find(|f| f.n == n).cloned() else {
                        return bad(
                            l,
                            format!(
                                "{} {} {n}",
                                self.structs[s].name,
                                t("no tiene el campo", "has no field")
                            ),
                        );
                    };
                    let p = self.field(this(self), &f);
                    let a = self.args(end)?;
                    let e = match &f.y {
                        Ty::Struct(k) if a.len() != 1 || a[0].1 != f.y => self.construct(*k, p, a, l)?,
                        Ty::Obj(c) => {
                            let a = self.obj_args(*c, a, l)?;
                            self.set(p, N::New(*c, a), &f.y)
                        }
                        _ => {
                            let mut a = a;
                            let Some((e, y)) = a.pop() else {
                                return bad(
                                    l,
                                    format!("{n}(): {}", t("falta el valor", "the value is missing")),
                                );
                            };
                            if let Ty::Struct(k) = &f.y {
                                N::Copy(b(p), b(e), self.structs[*k].size)
                            } else {
                                let e = self.conv(e, &y, &f.y, l)?;
                                self.set(p, e, &f.y)
                            }
                        }
                    };
                    v.push(St::Ex(e))
                }
                if !self.eat(",") {
                    break;
                }
            }
        }
        if let Some(p) = base.filter(|p| self.has_ctor(*p)) {
            let e = self.construct(p, this(self), vec![], l)?;
            v.insert(0, St::Ex(e))
        }
        o.extend(v.into_iter().map(|s| (l, s)));
        Ok(())
    }
    fn has_ctor(&self, s: usize) -> bool {
        let n = &self.structs[s].name;
        self.by.contains_key(&format!("{n}::{n}"))
    }
    /// Call the constructor of a struct on a place.
    fn construct(&mut self, s: usize, at: N, a: Vec<E>, l: u32) -> Res<N> {
        let n = self.structs[s].name.clone();
        let Some(c) = self.by.get(&format!("{n}::{n}")).cloned() else {
            return bad(
                l,
                format!(
                    "{n} {}",
                    t(
                        "no tiene constructor; dale valores entre { }",
                        "has no constructor; give it values between { }"
                    )
                ),
            );
        };
        Ok(self.call(&c, &n, Some(N::Addr(b(at))), a, l)?.0)
    }
    /// Place of a field of the struct at `p`.
    fn field(&self, p: N, f: &Field) -> N {
        let q = N::Fld(b(p), f.at);
        match f.bit {
            Some((sh, w)) => N::Bits(b(q), sh, w, matches!(f.y, Ty::Int(_, true))),
            None => q,
        }
    }
    /// A method, looking in the base classes too.
    fn find_method(&self, s: usize, n: &str) -> Option<Vec<usize>> {
        let q = &self.structs[s];
        self.by.get(&format!("{}::{n}", q.name)).cloned().or_else(|| self.find_method(q.base?, n))
    }
    fn hidden(&self, s: usize, n: &str) -> bool {
        let mut at = self.this;
        while let Some(q) = at {
            if q == s {
                return false;
            }
            at = self.structs[q].base
        }
        self.structs[s].hidden.iter().any(|h| h == n)
            && self.structs[s]
                .base
                .map_or(true, |p| !self.structs[p].f.iter().any(|f| f.n == n) || self.hidden(p, n))
    }
    fn enumeration(&mut self) -> Res<Ty> {
        self.eatw("class");
        let y = Ty::Int(self.ib, true);
        if let K::Id(n) = self.k() {
            let n = n.clone();
            self.i += 1;
            self.types.insert(n, y.clone());
        }
        if self.eat(":") {
            self.spec()?;
        }
        if self.eat("{") {
            let mut v = 0;
            while !self.eat("}") {
                let n = self.name()?;
                if self.eat("=") {
                    let l = self.line();
                    let (e, _) = self.cond()?;
                    v = self.konst(&e, l)?;
                }
                let var = Var::konst(y.clone(), Val::I(v));
                if let Some(s) = self.scopes.last_mut() {
                    s.insert(n, var);
                } else {
                    self.globals.insert(n, var);
                }
                v += 1;
                if !self.eat(",") {
                    self.need("}")?;
                    break;
                }
            }
        }
        Ok(y)
    }
    fn declarator(&mut self, mut y: Ty) -> Res<(Ty, String)> {
        loop {
            if self.eat("*") {
                y = Ty::Ptr(Box::new(y));
                while matches!(self.word(), "const" | "volatile" | "PROGMEM") {
                    self.i += 1
                }
            } else if self.eat("&") {
                y = Ty::Ref(Box::new(y))
            } else {
                break;
            }
        }
        while matches!(self.word(), "IRAM_ATTR" | "ICACHE_RAM_ATTR") {
            self.i += 1
        }
        if self.is("(") && matches!(self.at(1), K::Op("*")) {
            self.i += 2;
            let n = if matches!(self.k(), K::Id(_)) { self.name()? } else { String::new() };
            let c = self.dims()?;
            self.need(")")?;
            let mut x = if self.is("[") {
                let d = self.dims()?;
                Ty::Ptr(Box::new(d.into_iter().rev().fold(y, |y, d| Ty::Arr(Box::new(y), d))))
            } else {
                let args = self.params()?.into_iter().map(|a| a.0).collect();
                Ty::Fun(Rc::new(Sig { ret: y, args }))
            };
            for d in c.into_iter().rev() {
                x = Ty::Arr(Box::new(x), d)
            }
            return Ok((x, n));
        }
        let n = if matches!(self.k(), K::Id(_)) { self.name()? } else { String::new() };
        let dims = self.dims()?;
        while matches!(self.word(), "PROGMEM") {
            self.i += 1
        }
        for d in dims.into_iter().rev() {
            y = Ty::Arr(Box::new(y), d)
        }
        Ok((y, n))
    }
    fn dims(&mut self) -> Res<Vec<usize>> {
        let mut dims = vec![];
        while self.eat("[") {
            if self.eat("]") {
                dims.push(0);
                continue;
            }
            let l = self.line();
            let (e, _) = self.cond()?;
            let Some(v) = fold(&e) else {
                return bad(
                    l,
                    t(
                        "El tamaño del arreglo debe ser constante: un número, un #define o una const con valor fijo",
                        "The array size must be constant: a number, a #define or a const with a fixed value",
                    ),
                );
            };
            let v = if let Val::I(v) = v { v } else { -1 };
            if !(0..200_000).contains(&v) {
                return bad(l, t("Ese tamaño de arreglo no es válido", "That array size is not valid"));
            }
            dims.push(v as usize);
            self.need("]")?
        }
        Ok(dims)
    }
    fn konst(&self, n: &N, l: u32) -> Res<i64> {
        fold(n)
            .ok_or(Bad {
                msg: t("Aquí va un número constante", "This needs a constant number").into(),
                line: l,
            })
            .map(|v| match v {
                Val::F(f) => f as i64,
                Val::I(i) => i,
                _ => 0,
            })
    }
    fn alloc(&mut self, y: &Ty) -> usize {
        let a = self.top.next_multiple_of(self.align_of(y));
        self.top = a + self.size_of(y);
        self.size = self.size.max(self.top);
        a
    }
    // ---- top level ----
    /// Reads a whole file. Gives back what sets the global variables up, in order.
    fn top_level(&mut self) -> Res<Vec<(u32, St)>> {
        // a declaration that uses something written further down waits for the end
        let mut later: Vec<Res<(u32, Vec<St>)>> = vec![];
        let mut wait: Vec<(usize, usize)> = vec![];
        while !matches!(self.k(), K::End) {
            let start = self.i;
            let l = self.line();
            if self.eat(";") {
                continue;
            }
            if self.word() == "typedef" {
                self.typedef()?;
                continue;
            }
            if self.word() == "using" {
                while !self.eat(";") {
                    self.i += 1;
                    if matches!(self.k(), K::End) {
                        break;
                    }
                }
                continue;
            }
            if matches!(self.word(), "template" | "namespace") {
                return bad(
                    l,
                    if self.word() == "template" {
                        t(
                            "las plantillas (template) no están soportadas; escribe la función una vez por cada tipo",
                            "templates are not supported; write the function once for each type",
                        )
                    } else {
                        t("namespace no está soportado; quítalo", "namespace is not supported; remove it")
                    },
                );
            }
            if self.word() == "extern" && matches!(self.at(1), K::Str(_)) {
                self.i += 2;
                self.eat("{");
                continue;
            }
            if self.eat("}") {
                self.hint(l, t("sobra una }", "there is an extra }").into());
                continue;
            }
            if self.word() == "ISR" && matches!(self.at(1), K::Op("(")) {
                self.i += 2;
                let v = self.name()?;
                if self.eat(",") {
                    self.name()?;
                }
                self.need(")")?;
                match crate::vm::vector(self.chip, &v) {
                    Some(true) => {}
                    Some(false) => self.notes.push((
                        l,
                        format!(
                            "{v}: {}",
                            t("esa interrupción no se simula", "that interrupt is not simulated")
                        ),
                    )),
                    None => {
                        return bad(
                            l,
                            format!(
                                "ISR({v}): {}",
                                if self.chip.core == "avr" {
                                    t(
                                        "este chip no tiene ese vector de interrupción",
                                        "this chip has no such interrupt vector",
                                    )
                                } else {
                                    t("ISR() es solo para AVR", "ISR() is only for AVR")
                                }
                            ),
                        )
                    }
                }
                let at = self.i;
                self.skip_group()?;
                let f = self.function(format!("ISR({v})"), Ty::Void, vec![], l, true);
                self.bodies[f] = Some((self.tk.clone(), at));
                self.vectors.insert(v, f);
                continue;
            }
            if let Some(w) = api::missing(self.word()).filter(|_| self.word().starts_with(char::is_uppercase))
            {
                return bad(l, format!("{}: {w}", self.word()));
            }
            let mut isr = self.isr_mark()?;
            if self.chip.core == "pic" && self.word() == "__CONFIG" {
                return bad(
                    l,
                    t(
                        "__CONFIG() es del compilador viejo; en XC8 se escribe #pragma config FOSC = XT, WDTE = OFF",
                        "__CONFIG() belongs to the old compiler; XC8 takes #pragma config FOSC = XT, WDTE = OFF",
                    ),
                );
            }
            // Led::Led(int p) { … }
            if let (Some(Ty::Struct(s)), K::Op("::"), K::Id(m)) =
                (self.types.get(self.word()).cloned(), self.at(1).clone(), self.at(2).clone())
            {
                self.i += 3;
                self.outside(s, m, Ty::Void, l)?;
                continue;
            }
            if !self.is_type() {
                return bad(
                    l,
                    if matches!(self.at(1), K::Op("(")) {
                        format!(
                            "{} {} {}",
                            t("La instrucción", "The statement"),
                            self.shown(),
                            t(
                                "está fuera de una función. ¿Sobra una llave } antes?",
                                "is outside a function. Is there an extra } before it?"
                            )
                        )
                    } else {
                        format!("{} {}", t("No conozco el tipo", "Unknown type"), self.shown())
                    },
                );
            }
            let (y, ..) = self.spec()?;
            if self.eat(";") {
                continue;
            }
            isr |= self.isr_mark()?;
            let first = self.declarator(y);
            if let (Ok((y, n)), true) = (&first, self.is("::")) {
                let Some(Ty::Struct(s)) = self.types.get(n).cloned() else {
                    return bad(l, format!("{} {n}", t("No existe la clase", "There is no class")));
                };
                let y = y.clone();
                self.i += 1;
                let m = self.name()?;
                self.outside(s, m, y, l)?;
                continue;
            }
            // an array size may need a constant that is only known later
            let (y, n) = first.unwrap_or((Ty::Void, "?".into()));
            if n.is_empty() {
                return bad(
                    l,
                    format!("{} {}", t("Falta un nombre antes de", "A name is missing before"), self.shown()),
                );
            }
            if self.is("(") && !matches!(y, Ty::Obj(_)) && self.params_ahead() {
                let args = self.params()?;
                if self.eat(";") {
                    self.function(n, y, args, l, false);
                    continue;
                }
                if !self.is("{") {
                    return bad(self.line(), format!("{} {n}()", t("Falta { después de", "Missing { after")));
                }
                let at = self.i;
                self.skip_group()?;
                // CubeMX writes this one; the clock is already set here
                if l > 0 && self.chip.core == "stm32" && n == "SystemClock_Config" {
                    continue;
                }
                let f = self.function(n.clone(), y, args, l, true);
                self.bodies[f] = Some((self.tk.clone(), at));
                if isr {
                    self.vectors.insert(n, f);
                }
                continue;
            }
            self.i = start;
            let (notes, ram, used) = (self.notes.len(), self.ram, self.data.len());
            match self.decl(true) {
                Ok(s) => later.push(Ok((l, s))),
                Err(e) => {
                    self.notes.truncate(notes);
                    self.ram = ram;
                    self.globals.retain(|_, v| !matches!(v.at, Place::G(a) if a >= used));
                    wait.push((start, later.len()));
                    later.push(Err(e));
                    self.i = start;
                    let mut d = 0;
                    loop {
                        match self.k() {
                            K::Op("(") | K::Op("[") | K::Op("{") => d += 1,
                            K::Op(")") | K::Op("]") | K::Op("}") => d -= 1,
                            K::Op(";") if d == 0 => {
                                self.i += 1;
                                break;
                            }
                            K::End => {
                                return bad(l, format!("{} {n}", t("Falta ; después de", "Missing ; after")))
                            }
                            _ => {}
                        }
                        self.i += 1
                    }
                }
            }
        }
        for (at, k) in wait {
            self.i = at;
            let l = self.line();
            later[k] = Ok((l, self.decl(true)?))
        }
        let mut o = vec![];
        for x in later {
            let (l, v) = x?;
            o.extend(v.into_iter().map(|s| (l, s)))
        }
        Ok(o)
    }
    fn typedef(&mut self) -> Res<()> {
        self.i += 1;
        let (y, ..) = self.spec()?;
        loop {
            let (y, n) = self.declarator(y.clone())?;
            self.types.insert(n, y);
            if !self.eat(",") {
                break;
            }
        }
        self.need(";")
    }
    /// A method written outside its class, from its ( on.
    fn outside(&mut self, s: usize, m: String, ret: Ty, l: u32) -> Res<()> {
        let (hide, key) = (self.hidden(s, &m), format!("{}::{m}", self.structs[s].name));
        if !self.by.contains_key(&key) {
            return bad(
                l,
                format!("{key}() {}", t("no está declarado en la clase", "is not declared in the class")),
            );
        }
        if !self.is("(") {
            return bad(l, format!("{} {key}", t("Falta ( después de", "Missing ( after")));
        }
        self.method(s, m, ret, l, false)?;
        let _ = hide;
        Ok(())
    }
    /// `__interrupt()` or `interrupt` in front of a PIC interrupt function.
    fn isr_mark(&mut self) -> Res<bool> {
        if self.chip.core != "pic" || !matches!(self.word(), "interrupt" | "__interrupt") {
            return Ok(false);
        }
        self.i += 1;
        if self.is("(") {
            self.skip_group()?
        }
        Ok(true)
    }
    fn params_ahead(&mut self) -> bool {
        if matches!(self.at(1), K::Op(")")) {
            return true;
        }
        let s = self.i;
        self.i += 1;
        let r = self.is_type();
        self.i = s;
        r
    }
    fn params(&mut self) -> Res<Args> {
        self.need("(")?;
        let mut v = vec![];
        if self.word() == "void" && matches!(self.at(1), K::Op(")")) {
            self.i += 1
        }
        while !self.eat(")") {
            if !v.is_empty() {
                self.need(",")?
            }
            let (y, _, ct, _) = self.spec()?;
            let (y, n) = self.declarator(y)?;
            let y = match y {
                Ty::Arr(e, _) => Ty::Ptr(e),
                // nothing can change it, so a copy does the same and takes any value
                Ty::Ref(e) if ct => *e,
                y => y,
            };
            let mut def = None;
            if self.eat("=") {
                let a = self.i;
                let mut d = 0;
                while !(d == 0 && (self.is(",") || self.is(")"))) {
                    match self.k() {
                        K::Op("(") => d += 1,
                        K::Op(")") => d -= 1,
                        K::End => break,
                        _ => {}
                    }
                    self.i += 1
                }
                def = Some(self.tk[a..self.i].to_vec())
            }
            v.push((y, n, def))
        }
        Ok(v)
    }
    fn function(&mut self, name: String, ret: Ty, args: Args, line: u32, body: bool) -> usize {
        let ids = self.by.get(&name).cloned().unwrap_or_default();
        let new = |args| Func {
            name: name.clone(),
            ret: ret.clone(),
            args,
            cells: vec![],
            size: 0,
            body: None,
            line,
            of: None,
        };
        if let (Some(i), true) = (ids.iter().copied().find(|i| self.funcs[*i].line == 0), line > 0) {
            if !body && self.funcs[i].args.len() == args.len() {
                return i; // only announced: the library already has it
            }
            // the program's version wins over the library's
            self.funcs[i] = new(args);
            self.bodies[i] = None;
            return i;
        }
        let same = |o: &Func| o.args.len() == args.len() && o.args.iter().zip(&args).all(|(a, c)| a.0 == c.0);
        if let Some(i) = ids.iter().copied().find(|i| same(&self.funcs[*i])) {
            if !body {
                return i;
            }
            let old = &self.funcs[i];
            if self.bodies[i].is_some() {
                let l = old.line;
                self.hint(
                    line,
                    format!(
                        "{name}() {} {l}; {}",
                        t("ya estaba definida en la línea", "was already defined on line"),
                        t("se usa esta", "this one is used")
                    ),
                )
            }
            let old = &self.funcs[i];
            let of = old.of;
            let keep =
                args.into_iter().zip(&old.args).map(|(a, d)| (a.0, a.1, a.2.or(d.2.clone()))).collect();
            self.funcs[i] = new(keep);
            self.funcs[i].of = of;
            self.bodies[i] = None;
            return i;
        }
        self.funcs.push(new(args));
        self.bodies.push(None);
        let i = self.funcs.len() - 1;
        self.by.entry(name).or_default().push(i);
        i
    }
    // ---- declarations ----
    fn place(p: &Place, off: usize) -> N {
        match p {
            Place::L(a) => N::Local(a + off),
            Place::G(a) => N::Global(a + off),
            Place::K(v) => N::C(v.clone()),
        }
    }
    fn decl(&mut self, global: bool) -> Res<Vec<St>> {
        let start = self.i;
        let (y0, st, ct, auto) = self.spec()?;
        let flash = self.tk[start..self.i].iter().any(|k| k.k == K::Id("PROGMEM".into()));
        let mut out = vec![];
        if self.eat(";") {
            return Ok(out);
        }
        loop {
            let l = self.line();
            let (mut y, n) = self.declarator(y0.clone())?;
            if n.is_empty() {
                return bad(
                    l,
                    format!(
                        "{} {}",
                        t("Falta el nombre de la variable antes de", "The variable name is missing before"),
                        self.shown()
                    ),
                );
            }
            if !global && self.scopes.last().unwrap().contains_key(&n) {
                return bad(l, format!("{n} {}", t("ya está declarada aquí", "is already declared here")));
            }
            if self.is("(") && (self.params_ahead() || matches!(y, Ty::Void)) && !global {
                let s = self.i;
                self.skip_group()?;
                if self.is("{") {
                    return bad(
                        l,
                        format!(
                            "{n}(): {}",
                            t(
                                "una función no va dentro de otra; revisa que la anterior cierre su }",
                                "a function cannot be inside another one; check that the one above closes its }"
                            )
                        ),
                    );
                }
                if self.is(";") && !matches!(y, Ty::Obj(_)) {
                    self.i = s;
                    let args = self.params()?;
                    self.function(n, y, args, l, false);
                    break;
                }
                self.i = s
            }
            if auto {
                if !self.eat("=") {
                    return bad(l, t("auto necesita un valor inicial", "auto needs an initial value"));
                }
                let (e, ey) = self.assign()?;
                let e = if matches!(ey, Ty::Arr(..)) { N::Addr(b(e)) } else { e };
                let ey = decay(ey);
                let at = if global { Place::G(self.galloc(&ey)) } else { Place::L(self.alloc(&ey)) };
                let p = Self::place(&at, 0);
                out.push(St::Ex(if let Ty::Struct(_) = ey {
                    N::Copy(b(p), b(e), self.size_of(&ey))
                } else {
                    self.set(p, e, &ey)
                }));
                self.put(global, n, ey, at, ct);
                if !self.eat(",") {
                    break;
                }
                continue;
            }
            if y == Ty::Void {
                return bad(l, t("Una variable no puede ser void", "A variable cannot be void"));
            }
            if let Ty::Ref(e) = &y {
                if ct && !matches!(**e, Ty::Struct(_)) {
                    y = (**e).clone()
                }
            }
            if let Ty::Struct(s) = inner(&y) {
                if !self.structs[s].done {
                    return bad(
                        l,
                        format!(
                            "{} {}",
                            t("No existe el struct", "There is no struct"),
                            self.structs[s].name
                        ),
                    );
                }
            }
            if let Ty::Arr(e, 0) = &y {
                if matches!(self.k(), K::Op("=")) {
                    let k = match (self.at(1), self.at(2)) {
                        (K::Str(s), _) | (K::Op("{"), K::Str(s)) if e.byte() => s.len() + 1,
                        _ => {
                            let flat = !matches!(self.at(2), K::Op("{"));
                            let s = self.i;
                            self.i += 2;
                            let mut c = 0;
                            let mut d = 0;
                            let mut any = false;
                            loop {
                                match self.k() {
                                    K::Op("{") | K::Op("(") | K::Op("[") => {
                                        d += 1;
                                        any = true
                                    }
                                    K::Op("}") if d == 0 => {
                                        if any {
                                            c += 1
                                        }
                                        break;
                                    }
                                    K::Op("}") | K::Op(")") | K::Op("]") => d -= 1,
                                    K::Op(",") if d == 0 => {
                                        c += 1;
                                        any = false
                                    }
                                    K::End => return bad(l, t("Falta }", "Missing }")),
                                    _ => any = true,
                                }
                                self.i += 1
                            }
                            self.i = s;
                            let mut leaf = 1;
                            let mut q: &Ty = e;
                            while let (Ty::Arr(e, n), true) = (q, flat) {
                                leaf *= n.max(&1);
                                q = e
                            }
                            if leaf > 1 && !q.byte() {
                                (c + leaf - 1) / leaf
                            } else {
                                c
                            }
                        }
                    };
                    y = Ty::Arr(e.clone(), k)
                } else {
                    return bad(
                        l,
                        format!(
                            "{} {n}",
                            t("Dale tamaño o valores al arreglo", "Give a size or values to the array")
                        ),
                    );
                }
            }
            let ext = self.tk[start].k == K::Id("extern".into()) && !self.is("=");
            if global
                && !ext
                && self
                    .globals
                    .get(&n)
                    .map_or(false, |v| !v.ext && matches!(v.at, Place::G(a) if a >= self.ram.1))
            {
                self.hint(
                    l,
                    format!(
                        "{n} {}",
                        t("ya estaba declarada; se usa esta", "was already declared; this one is used")
                    ),
                )
            }
            let g = global || st;
            let at = if g { Place::G(self.galloc(&y)) } else { Place::L(self.alloc(&y)) };
            if global {
                let flash = flash
                    || self.tk[start..]
                        .iter()
                        .take_while(|k| k.k != K::Op(";"))
                        .any(|k| k.k == K::Id("PROGMEM".into()));
                self.ram.0 += if flash { 0 } else { self.size_of(&y) };
                self.ram.2 = if self.ram.2 == 0 { l } else { self.ram.2 }
            }
            if ct && y.num() && self.is("=") {
                self.i += 1;
                let (e, ey) = self.assign()?;
                let e = self.conv(e, &ey, &y, l)?;
                let k = fold(&e);
                self.put(global, n.clone(), y.clone(), at.clone(), true);
                match (k, &at) {
                    (Some(v), Place::G(a)) => {
                        write(&mut self.data, *a, ck(&y, self.ib / 8), &v);
                        self.keep(global, &n, v)
                    }
                    (k, _) => {
                        let s = St::Ex(self.set(Self::place(&at, 0), e, &y));
                        if g && !global {
                            self.once(l, vec![s], &mut out)
                        } else {
                            out.push(s)
                        }
                        if let Some(v) = k {
                            self.keep(global, &n, v)
                        }
                    }
                }
                if !self.eat(",") {
                    break;
                }
                continue;
            }
            self.put(global, n.clone(), y.clone(), at.clone(), ct);
            if let (true, Some(v)) = (ext && global, self.globals.get_mut(&n)) {
                v.ext = true
            }
            let mut init = vec![];
            if let Ty::Ref(r) = &y {
                self.need("=")?;
                let (p, py) = self.unary()?;
                if **r != py {
                    return bad(
                        l,
                        t("La referencia no es del mismo tipo", "The reference has a different type"),
                    );
                }
                let a = self.addr(p, l)?;
                init.push(St::Ex(self.set(Self::place(&at, 0), a, &y)))
            } else {
                if let (false, Place::L(a)) = (g, &at) {
                    init.push(St::Zero(*a, self.size_of(&y)))
                }
                let given = !matches!(self.k(), K::Op(";" | ","));
                if !matches!(y, Ty::Obj(_)) {
                    self.defaults(&y, &at, 0, if given { 0 } else { 2 }, l, &mut init)?
                }
                if let Ty::Obj(c) = y {
                    let args = if self.eat("(") {
                        self.args(")")?
                    } else if self.eat("=") {
                        if self.word() == objs::name(c) && matches!(self.at(1), K::Op("(")) {
                            self.i += 2;
                            self.args(")")?
                        } else {
                            return bad(
                                l,
                                format!(
                                    "{} {}",
                                    t("Declara así:", "Declare it like this:"),
                                    format!("{} {n}(…);", objs::name(c))
                                ),
                            );
                        }
                    } else if self.eat("{") {
                        self.args("}")?
                    } else {
                        vec![]
                    };
                    let a = self.obj_args(c, args, l)?;
                    init.push(St::Ex(self.set(Self::place(&at, 0), N::New(c, a), &y)))
                } else if let (Ty::Struct(s), true) = (&y, self.is("(")) {
                    self.i += 1;
                    let a = self.args(")")?;
                    let e = self.construct(*s, Self::place(&at, 0), a, l)?;
                    init.push(St::Ex(e))
                } else if self.eat("=") || self.is("{") {
                    self.init(&y, &at, 0, false, &mut init)?
                } else if self.eat("(") {
                    let (e, ey) = self.expr()?;
                    self.need(")")?;
                    let e = self.conv(e, &ey, &y, l)?;
                    init.push(St::Ex(self.set(Self::place(&at, 0), e, &y)))
                }
            }
            if st && !global {
                self.once(l, init, &mut out)
            } else {
                out.extend(init)
            }
            if !self.eat(",") {
                break;
            }
        }
        self.need(";")?;
        Ok(out)
    }
    /// Statements that only run the first time.
    fn once(&mut self, l: u32, v: Vec<St>, out: &mut Vec<St>) {
        let f = self.data.len();
        self.data.push(0);
        out.push(St::Once(f, Box::new(St::Block(v.into_iter().map(|s| (l, s)).collect()))))
    }
    fn galloc(&mut self, y: &Ty) -> usize {
        let a = self.data.len().next_multiple_of(self.align_of(y));
        self.data.resize(a + self.size_of(y), 0);
        a
    }
    fn put(&mut self, global: bool, n: String, ty: Ty, at: Place, ct: bool) {
        self.note_sym(&n, &ty, &at, global);
        let v = Var { ty, at, k: None, ct, ext: false };
        if global || self.scopes.is_empty() {
            self.globals.insert(n, v);
        } else {
            self.scopes.last_mut().unwrap().insert(n, v);
        }
    }
    /// Write down a variable of the program (not one of the library) so it can be shown.
    fn note_sym(&mut self, n: &str, ty: &Ty, at: &Place, global: bool) {
        let args = self.cf.is_some() && self.scopes.len() == 1 && !global;
        let line = if args { self.funcs[self.cf.unwrap()].line } else { self.prev_line() };
        let (at, stat) = match at {
            Place::L(a) => (*a, false),
            Place::G(a) => (*a, true),
            Place::K(_) => return,
        };
        let func = if global || self.scopes.is_empty() { None } else { self.cf };
        if line == 0 || n.is_empty() || func.map_or(false, |f| self.funcs[f].line == 0) {
            return;
        }
        self.syms.push(Sym {
            name: n.into(),
            func,
            stat,
            at,
            size: 0,
            from: if args { 0 } else { line },
            to: u32::MAX,
            show: Show::Other(""),
            text: false,
            ty: ty.clone(),
            deep: self.scopes.len(),
        })
    }
    /// Close a block: what was declared in it ends here.
    fn shut(&mut self) {
        self.scopes.pop();
        let (l, d, f) = (self.prev_line(), self.scopes.len(), self.cf);
        for s in self.syms.iter_mut().rev().take_while(|s| s.func == f && f.is_some()) {
            if s.deep > d && s.to == u32::MAX {
                s.to = l
            }
        }
    }
    fn shape(&self, y: &Ty, text: &mut bool) -> Show {
        match y {
            Ty::Char(_) => Show::Chr(self.ck(y)),
            Ty::Int(8, _) => Show::Val(self.ck(y)),
            Ty::Arr(e, n) if matches!(**e, Ty::Char(_)) => Show::Text(*n),
            Ty::Arr(e, n) => Show::Arr(Box::new(self.shape(e, text)), self.step(e), *n),
            Ty::Struct(s) => {
                let f = self.structs[*s].f.iter().filter(|f| f.bit.is_none());
                Show::Struct(f.map(|f| (f.n.clone(), f.at, self.shape(&f.y, text))).collect())
            }
            Ty::Str => {
                *text = true;
                Show::Val(Ck::S)
            }
            Ty::Obj(_) => Show::Other(t("objeto", "object")),
            Ty::Fun(_) => Show::Other(t("función", "function")),
            Ty::Void => Show::Other("void"),
            _ => Show::Val(self.ck(y)),
        }
    }
    /// Remember the value of a constant.
    fn keep(&mut self, global: bool, n: &str, v: Val) {
        let m = if global || self.scopes.is_empty() {
            &mut self.globals
        } else {
            self.scopes.last_mut().unwrap()
        };
        if let Some(x) = m.get_mut(n) {
            x.k = Some(v)
        }
    }
    /// Starting values written in the struct, its library objects and its constructor without values.
    /// `ctor`: 0 leave constructors alone, 1 run them if they take nothing, 2 and complain if they cannot.
    fn defaults(&mut self, y: &Ty, at: &Place, off: usize, ctor: u8, l: u32, o: &mut Vec<St>) -> Res<()> {
        match y {
            Ty::Struct(s) => {
                for f in self.structs[*s].f.clone() {
                    if let Some(d) = f.def {
                        let (sv, si) =
                            (std::mem::replace(&mut self.tk, Rc::new(d)), std::mem::replace(&mut self.i, 0));
                        let r = self.init(&f.y, at, off + f.at, false, o);
                        self.tk = sv;
                        self.i = si;
                        r?
                    } else {
                        self.defaults(&f.y, at, off + f.at, 1, l, o)?
                    }
                }
                if ctor > 0 && self.has_ctor(*s) {
                    let n = self.structs[*s].name.clone();
                    let zero = self.by[&format!("{n}::{n}")]
                        .iter()
                        .any(|f| self.funcs[*f].args.iter().skip(1).all(|a| a.2.is_some()));
                    if zero {
                        let e = self.construct(*s, Self::place(at, off), vec![], l)?;
                        o.push(St::Ex(e))
                    } else if ctor == 2 {
                        return bad(
                            l,
                            format!(
                                "{n} {}",
                                t(
                                    "necesita los datos de su constructor",
                                    "needs the values of its constructor"
                                )
                            ),
                        );
                    }
                }
            }
            Ty::Arr(e, n) if matches!(inner(e), Ty::Struct(_) | Ty::Obj(_)) => {
                let sz = self.size_of(e);
                for i in 0..*n {
                    self.defaults(e, at, off + i * sz, ctor, l, o)?
                }
            }
            Ty::Obj(c) if objs::ctor(*c).0 == 0 => {
                o.push(St::Ex(self.set(Self::place(at, off), N::New(*c, vec![]), y)))
            }
            _ => {}
        }
        Ok(())
    }
    /// Values for a variable. `flat`: they come inside the { } of something bigger, without their own.
    fn init(&mut self, y: &Ty, at: &Place, off: usize, flat: bool, o: &mut Vec<St>) -> Res<()> {
        let l = self.line();
        match y {
            Ty::Arr(e, n) => {
                let par = self.is("{") && matches!(self.at(1), K::Str(_)) && e.byte();
                if let (K::Str(s), true) = (if par { self.at(1) } else { self.k() }, e.byte()) {
                    let by = s.clone().into_bytes();
                    self.i += 1 + 2 * par as usize;
                    if by.len() > *n {
                        return bad(
                            l,
                            t("El texto no cabe en el arreglo", "The text does not fit in the array"),
                        );
                    }
                    if by.len() == *n {
                        self.hint(
                            l,
                            format!(
                                "{} {}",
                                t(
                                    "el texto llena el arreglo y no queda lugar para su cero final; dale",
                                    "the text fills the array and leaves no room for its final zero; make it"
                                ),
                                n + 1
                            ),
                        )
                    }
                    for (i, c) in by.iter().enumerate() {
                        let p = Self::place(at, off + i);
                        o.push(St::Ex(self.set(p, N::C(Val::I(*c as i64)), e)))
                    }
                    return Ok(());
                }
                let sz = self.size_of(e);
                if !self.eat("{") {
                    if !flat {
                        return bad(
                            l,
                            t("Los valores del arreglo van entre { }", "Array values go between { }"),
                        );
                    }
                    for i in 0..*n {
                        self.init(e, at, off + i * sz, true, o)?;
                        if i + 1 < *n && !self.more() {
                            break;
                        }
                    }
                    return Ok(());
                }
                let mut i = 0;
                while !self.eat("}") {
                    if self.eat("[") {
                        let l = self.line();
                        let (x, _) = self.cond()?;
                        i = self.konst(&x, l)? as usize;
                        self.need("]")?;
                        self.need("=")?
                    }
                    if i >= *n {
                        return bad(
                            self.line(),
                            format!(
                                "{} {n}",
                                t(
                                    "Hay más valores que el tamaño del arreglo:",
                                    "More values than the array holds:"
                                )
                            ),
                        );
                    }
                    self.init(e, at, off + i * sz, true, o)?;
                    i += 1;
                    if !self.eat(",") {
                        self.need("}")?;
                        break;
                    }
                }
                Ok(())
            }
            Ty::Struct(s) => {
                if self.is("{") && self.has_ctor(*s) {
                    self.i += 1;
                    let a = self.args("}")?;
                    let e = self.construct(*s, Self::place(at, off), a, l)?;
                    o.push(St::Ex(e));
                    return Ok(());
                }
                let par = self.eat("{");
                if !par {
                    let (i, k) = (self.i, self.notes.len());
                    let r = self.assign();
                    match r {
                        Ok((e, Ty::Struct(c))) if c == *s => {
                            o.push(St::Ex(N::Copy(b(Self::place(at, off)), b(e), self.size_of(y))));
                            return Ok(());
                        }
                        Err(e) if !flat => return Err(e),
                        Ok((_, ey)) if !flat => {
                            return bad(
                                l,
                                format!(
                                    "{} {} {} {}",
                                    t("No puedo convertir", "Cannot convert"),
                                    self.show(&ey),
                                    t("a", "to"),
                                    self.show(y)
                                ),
                            )
                        }
                        _ => {}
                    }
                    self.i = i;
                    self.notes.truncate(k)
                }
                let f = self.structs[*s].f.clone();
                let last = if self.structs[*s].union { 1 } else { f.len() };
                let mut i = 0;
                while !(par && self.eat("}")) {
                    let mut named = false;
                    if self.eat(".") {
                        let n = self.name()?;
                        i = match f.iter().position(|x| x.n == n) {
                            Some(i) => i,
                            None => {
                                return bad(
                                    l,
                                    format!("{} {n}", t("No existe el campo", "There is no field")),
                                )
                            }
                        };
                        named = true;
                        self.need("=")?
                    }
                    let Some(x) = f.get(i).filter(|_| named || i < last) else {
                        return bad(l, t("Hay más valores que campos", "More values than fields"));
                    };
                    if x.bit.is_some() {
                        let (e, ey) = self.assign()?;
                        let e = self.conv(e, &ey, &x.y, l)?;
                        let p = self.field(Self::place(at, off), x);
                        o.push(St::Ex(self.set(p, e, &x.y)))
                    } else if matches!(
                        (self.k(), self.at(1), &x.y),
                        (K::Int(0, ..), K::Op("}"), Ty::Struct(_) | Ty::Arr(..))
                    ) {
                        self.i += 1
                    } else {
                        self.init(&x.y, at, off + x.at, true, o)?
                    }
                    i += 1;
                    if !par {
                        if i >= last || !self.more() {
                            break;
                        }
                    } else if !self.eat(",") {
                        self.need("}")?;
                        break;
                    }
                }
                Ok(())
            }
            _ => {
                let br = self.eat("{");
                if br && self.eat("}") {
                    return Ok(());
                }
                if let Ty::Obj(c) = y {
                    let (e, ey) = self.assign()?;
                    if ey != *y {
                        return bad(l, format!("{} {}(…)", t("Aquí va", "This needs"), objs::name(*c)));
                    }
                    o.push(St::Ex(self.set(Self::place(at, off), e, y)));
                    return Ok(());
                }
                let (e, ey) = self.assign()?;
                if br {
                    self.need("}")?
                }
                let e = self.conv(e, &ey, y, l)?;
                o.push(St::Ex(self.set(Self::place(at, off), e, y)));
                Ok(())
            }
        }
    }
    /// Eat a comma that has another value after it.
    fn more(&mut self) -> bool {
        self.is(",") && !matches!(self.at(1), K::Op("}")) && self.eat(",")
    }
    // ---- statements ----
    fn block(&mut self) -> Res<St> {
        let open = self.line();
        self.need("{")?;
        self.deeper()?;
        self.scopes.push(HashMap::new());
        let top = self.top;
        let mut v = vec![];
        while !self.eat("}") {
            if matches!(self.k(), K::End) {
                return bad(open, t("Esta { nunca se cierra", "This { is never closed"));
            }
            let l = self.line();
            if self.is_type() && !self.ctor_ahead() {
                for s in self.decl(false)? {
                    v.push((l, s))
                }
            } else {
                let s = self.stmt()?;
                v.push((l, s))
            }
        }
        self.shut();
        self.top = top;
        self.path.pop();
        self.depth -= 1;
        Ok(St::Block(v))
    }
    fn deeper(&mut self) -> Res<()> {
        self.depth += 1;
        self.blocks += 1;
        self.path.push(self.blocks);
        if self.depth > 200 {
            return bad(
                self.line(),
                t("El programa está demasiado anidado", "The program is nested too deeply"),
            );
        }
        Ok(())
    }
    fn ctor_ahead(&self) -> bool {
        matches!(self.at(1), K::Op("(")) && matches!(self.k(), K::Id(_)) && !matches!(self.at(2), K::Op("*"))
    }
    fn body(&mut self) -> Res<Box<St>> {
        self.deeper()?;
        let l = self.line();
        self.scopes.push(HashMap::new());
        let s = if self.is_type() && !self.ctor_ahead() {
            St::Block(self.decl(false)?.into_iter().map(|s| (l, s)).collect())
        } else {
            St::Block(vec![(l, self.stmt()?)])
        };
        self.shut();
        self.path.pop();
        self.depth -= 1;
        Ok(Box::new(s))
    }
    fn test(&mut self) -> Res<N> {
        let l = self.line();
        let par = self.is("(");
        let (e, y) = self.expr()?;
        if matches!(e, N::Set(..)) && !par {
            self.hint(
                l,
                t(
                    "un solo = guarda el valor; para comparar se usa ==",
                    "a single = stores the value; use == to compare",
                )
                .into(),
            )
        }
        self.truthy(e, &y, l)
    }
    /// A `;` right after if, for or while leaves them empty.
    fn stray(&mut self, w: &str, l: u32) {
        if self.is(";")
            && (w == "if" || matches!(self.at(1), K::Op("{")))
            && !matches!(self.at(1), K::Id(e) if e == "else")
        {
            self.hint(
                l,
                format!(
                    "{} {w}: {}",
                    t("hay un ; justo después del", "there is a ; right after the"),
                    t("lo que sigue no depende de él", "what follows does not depend on it")
                ),
            )
        }
    }
    fn truthy(&mut self, e: N, y: &Ty, l: u32) -> Res<N> {
        match y {
            Ty::Str | Ty::Void | Ty::Struct(_) => {
                bad(l, t("Esto no se puede usar como condición", "This cannot be used as a condition"))
            }
            Ty::Obj(_) => Ok(N::C(Val::I(1))),
            _ => Ok(e),
        }
    }
    fn stmt(&mut self) -> Res<St> {
        let l = self.line();
        if self.is("{") {
            return self.block();
        }
        if self.eat(";") {
            return Ok(St::Nop);
        }
        let w = self.word().to_string();
        match w.as_str() {
            "if" => {
                self.i += 1;
                self.need("(")?;
                let c = self.test()?;
                self.need(")")?;
                self.stray("if", l);
                let a = self.body()?;
                let z = if self.eatw("else") { Some(self.body()?) } else { None };
                Ok(St::If(c, a, z))
            }
            "while" => {
                self.i += 1;
                self.need("(")?;
                let c = self.test()?;
                self.need(")")?;
                self.stray("while", l);
                Ok(St::While(c, self.body()?))
            }
            "do" => {
                self.i += 1;
                let a = self.body()?;
                if !self.eatw("while") {
                    return bad(
                        self.line(),
                        t("Falta while después de do { }", "Missing while after do { }"),
                    );
                }
                self.need("(")?;
                let c = self.test()?;
                self.need(")")?;
                self.need(";")?;
                Ok(St::Do(a, c))
            }
            "for" => {
                self.i += 1;
                self.need("(")?;
                self.scopes.push(HashMap::new());
                let top = self.top;
                let s = self.i;
                if self.is_type() {
                    self.spec()?;
                    let r = self.eat("&");
                    if let (K::Id(n), K::Op(":")) = (self.k().clone(), self.at(1).clone()) {
                        self.i += 2;
                        let (a, ay) = self.expr()?;
                        self.need(")")?;
                        let it = Ty::Int(32, true);
                        let ptr = Ty::Ptr(Box::new(Ty::Void));
                        let ix = self.alloc(&it);
                        let base = self.alloc(&ptr);
                        let word = self.ch();
                        let (e, len) = match &ay {
                            Ty::Arr(e, k) => ((**e).clone(), N::C(Val::I(*k as i64))),
                            Ty::Str => (word, N::C(Val::I(0))),
                            _ => {
                                return bad(
                                    l,
                                    t("for (x : lista) necesita un arreglo", "for (x : list) needs an array"),
                                )
                            }
                        };
                        // a String is walked over a copy of its text
                        let text = ay == Ty::Str;
                        let sz = self.size_of(&e);
                        let y = if r && !text { Ty::Ref(Box::new(e.clone())) } else { e.clone() };
                        let cell = self.alloc(&y);
                        let bk = self.ck(&ptr);
                        let len = if text { N::Api(B::strlen, vec![N::LdL(base, bk)]) } else { len };
                        self.put(false, n, y.clone(), Place::L(cell), false);
                        let i = N::LdL(ix, self.ck(&it));
                        let src = N::Idx(b(N::LdL(base, bk)), b(i), sz);
                        let set = match &y {
                            Ty::Ref(_) => self.set(N::Local(cell), N::Addr(b(src)), &y),
                            Ty::Struct(_) | Ty::Arr(..) => N::Copy(b(N::Local(cell)), b(src), sz),
                            _ => self.set(N::Local(cell), N::Load(b(src), self.ck(&e)), &e),
                        };
                        let from = if text {
                            self.conv(a, &ay, &Ty::Ptr(Box::new(e.clone())), l)?
                        } else {
                            N::Addr(b(a))
                        };
                        let start = vec![
                            (l, St::Ex(self.set(N::Local(ix), N::C(Val::I(0)), &it))),
                            (l, St::Ex(self.set(N::Local(base), from, &ptr))),
                        ];
                        let body = self.body()?;
                        self.shut();
                        self.top = top;
                        let i = N::LdL(ix, self.ck(&it));
                        return Ok(St::For(
                            Box::new(St::Block(start)),
                            Some(N::Bin(Op::Lt, b(i), b(len), it.clone())),
                            Some(N::Inc(b(N::Local(ix)), 1, false, it)),
                            Box::new(St::Block(vec![(l, St::Ex(set)), (l, *body)])),
                        ));
                    }
                    self.i = s
                }
                let a = if self.eat(";") {
                    St::Nop
                } else if self.is_type() {
                    St::Block(self.decl(false)?.into_iter().map(|s| (l, s)).collect())
                } else {
                    let (e, _) = self.expr()?;
                    self.need(";")?;
                    St::Ex(e)
                };
                let c = if self.is(";") { None } else { Some(self.test()?) };
                self.need(";")?;
                let s = if self.is(")") { None } else { Some(self.expr()?.0) };
                self.need(")")?;
                self.stray("for", l);
                let bd = self.body()?;
                self.shut();
                self.top = top;
                Ok(St::For(Box::new(a), c, s, bd))
            }
            "switch" => {
                self.i += 1;
                self.need("(")?;
                let (e, y) = self.expr()?;
                if !y.whole() {
                    return bad(l, t("switch necesita un número entero", "switch needs a whole number"));
                }
                self.need(")")?;
                self.need("{")?;
                self.deeper()?;
                self.scopes.push(HashMap::new());
                let top = self.top;
                let mut cs = vec![];
                let mut v = vec![];
                while !self.eat("}") {
                    let l = self.line();
                    if self.eatw("case") {
                        let (x, _) = self.cond()?;
                        let k = self.konst(&x, l)?;
                        let mut to = k;
                        if self.eat("...") {
                            let (x, _) = self.cond()?;
                            to = self.konst(&x, l)?
                        }
                        self.need(":")?;
                        cs.push((Some((k, to)), v.len()))
                    } else if self.eatw("default") {
                        self.need(":")?;
                        cs.push((None, v.len()))
                    } else if matches!(self.k(), K::End) {
                        return bad(l, t("Falta }", "Missing }"));
                    } else if self.is_type() && !self.ctor_ahead() {
                        for s in self.decl(false)? {
                            v.push((l, s))
                        }
                    } else {
                        let s = self.stmt()?;
                        v.push((l, s))
                    }
                }
                self.shut();
                self.path.pop();
                self.depth -= 1;
                self.top = top;
                Ok(St::Switch(e, cs, v))
            }
            "break" => {
                self.i += 1;
                self.need(";")?;
                Ok(St::Break)
            }
            "continue" => {
                self.i += 1;
                self.need(";")?;
                Ok(St::Cont)
            }
            "return" => {
                self.i += 1;
                if self.eat(";") {
                    return Ok(St::Ret(None));
                }
                let r = self.ret.clone();
                if let (Ty::Struct(_), true) = (&r, self.is("{")) {
                    let e = self.filled(&r)?;
                    self.need(";")?;
                    return Ok(St::Ret(Some(e)));
                }
                let (e, y) = self.expr()?;
                self.need(";")?;
                if r == Ty::Void {
                    return if y == Ty::Void {
                        Ok(St::Block(vec![(l, St::Ex(e)), (l, St::Ret(None))]))
                    } else {
                        bad(l, t("Una función void no regresa un valor", "A void function returns no value"))
                    };
                }
                let e = self.conv(e, &y, &r, l)?;
                Ok(St::Ret(Some(e)))
            }
            "typedef" => {
                self.typedef()?;
                Ok(St::Nop)
            }
            "goto" => {
                self.i += 1;
                let n = self.name()?;
                self.need(";")?;
                let k = self.label(&n);
                self.jumps.push((n, self.path.clone(), l));
                Ok(St::Goto(k))
            }
            "asm" | "__asm__" | "__asm" => {
                self.i += 1;
                self.eatw("volatile");
                self.eatw("__volatile__");
                let nop = matches!(self.at(1), K::Str(s) if s.trim().eq_ignore_ascii_case("nop"));
                self.skip_group()?;
                self.eat(";");
                if !nop {
                    self.hint(
                        l,
                        t(
                            "el ensamblador no se ejecuta aquí; solo NOP",
                            "assembly does not run here; only NOP",
                        )
                        .into(),
                    )
                }
                Ok(St::Ex(N::Api(B::delayMicroseconds, vec![N::C(Val::I(0))])))
            }
            "try" | "throw" => bad(l, format!("'{w}' {}", t("no está soportado", "is not supported"))),
            "else" => bad(l, t("Hay un else sin su if", "There is an else without its if")),
            "elseif" | "elsif" | "elif" if matches!(self.at(1), K::Op("(")) => {
                bad(l, format!("{w}: {}", t("se escribe separado: else if", "it is two words: else if")))
            }
            "delete" => {
                self.i += 1;
                if self.eat("[") {
                    self.need("]")?
                }
                let (e, y) = self.unary()?;
                self.need(";")?;
                if !matches!(y, Ty::Ptr(_)) {
                    return bad(l, t("delete necesita un apuntador", "delete needs a pointer"));
                }
                Ok(St::Ex(N::Api(B::free, vec![e])))
            }
            _ if !w.is_empty() && matches!(self.at(1), K::Op(":")) => {
                self.i += 2;
                let k = self.label(&w);
                if self.marks.insert(k, self.path.clone()).is_some() {
                    return bad(
                        l,
                        format!("{w}: {}", t("esa etiqueta ya existe", "that label already exists")),
                    );
                }
                Ok(St::Label(k))
            }
            _ => {
                let (e, _) = self.expr()?;
                self.need(";")?;
                Ok(St::Ex(e))
            }
        }
    }
    fn label(&mut self, n: &str) -> usize {
        let k = self.labels.len();
        *self.labels.entry(n.into()).or_insert(k)
    }
    // ---- expressions ----
    fn expr(&mut self) -> Res<E> {
        let mut a = self.assign()?;
        while self.eat(",") {
            let c = self.assign()?;
            a = (N::Seq(b(a.0), b(c.0)), c.1)
        }
        Ok(a)
    }
    fn conv(&mut self, e: N, from: &Ty, to: &Ty, l: u32) -> Res<N> {
        let ok = |n| Ok(n);
        if let Ty::Ref(r) = to {
            return if **r == *from
                || matches!((&**r, from), (Ty::Struct(a), Ty::Struct(c)) if self.based(*c, *a))
            {
                self.addr(e, l)
            } else {
                bad(
                    l,
                    t(
                        "La referencia necesita una variable del mismo tipo",
                        "The reference needs a variable of the same type",
                    ),
                )
            };
        }
        if from == to && !matches!(from, Ty::Arr(..)) {
            return ok(e);
        }
        match (from, to) {
            (a, c) if a.num() && c.num() => ok(match (wide(e, a, c), c) {
                (N::C(v), c) => N::C(cast(v, c)),
                (e, c) => N::Conv(b(e), c.clone()),
            }),
            (Ty::Arr(x, _), Ty::Ptr(y))
                if x == y || **y == Ty::Void || (inner(x) == **y) || (x.whole() && y.whole()) =>
            {
                ok(N::Addr(b(e)))
            }
            (Ty::Fun(a), Ty::Fun(c))
                if !a.args.is_empty() && !c.args.is_empty() && a.args.len() != c.args.len() =>
            {
                bad(
                    l,
                    format!(
                        "{} {} {} {}",
                        t("La función recibe", "The function takes"),
                        a.args.len(),
                        t("valores y el apuntador espera", "values and the pointer expects"),
                        c.args.len()
                    ),
                )
            }
            (Ty::Ptr(_) | Ty::Fun(_), Ty::Ptr(_) | Ty::Fun(_)) => ok(e),
            (Ty::Ptr(_) | Ty::Fun(_), Ty::Bool) => ok(N::Conv(b(e), Ty::Bool)),
            (a, Ty::Ptr(_) | Ty::Fun(_)) if a.whole() => ok(N::Conv(b(e), to.clone())),
            (Ty::Ptr(_) | Ty::Fun(_), c) if c.whole() => ok(N::Conv(b(e), to.clone())),
            (Ty::Arr(..), c) if c.whole() => ok(N::Conv(b(N::Addr(b(e))), to.clone())),
            (_, Ty::Str) if *from != Ty::Void && !matches!(from, Ty::Struct(_) | Ty::Obj(_)) => {
                ok(self.text(e, from, None))
            }
            (Ty::Str, Ty::Ptr(c)) if c.byte() => {
                ok(N::StrM(objs::str_method("c_str").unwrap().0, b(e), vec![]))
            }
            (Ty::Obj(_), Ty::Bool) => ok(N::C(Val::I(1))),
            (Ty::Void, _) => {
                bad(l, t("Esa función no regresa ningún valor", "That function returns no value"))
            }
            _ => bad(
                l,
                format!(
                    "{} {} {} {}",
                    t("No puedo convertir", "Cannot convert"),
                    self.show(from),
                    t("a", "to"),
                    self.show(to)
                ),
            ),
        }
    }
    fn show(&self, y: &Ty) -> String {
        match y {
            Ty::Void => "void".into(),
            Ty::Bool => "bool".into(),
            Ty::Char(_) => "char".into(),
            Ty::Int(k, s) => format!("{}int{k}_t", if *s { "" } else { "u" }),
            Ty::Flt => "float".into(),
            Ty::Dbl => "double".into(),
            Ty::Str => "String".into(),
            Ty::Obj(c) => objs::name(*c).into(),
            Ty::Struct(s) => self.structs[*s].name.clone(),
            Ty::Arr(e, n) => format!("{}[{n}]", self.show(e)),
            Ty::Ptr(e) => format!("{}*", self.show(e)),
            Ty::Ref(e) => format!("{}&", self.show(e)),
            Ty::Fun(_) => t("función", "function").into(),
        }
    }
    fn text(&mut self, e: N, y: &Ty, f: Option<N>) -> N {
        match y {
            Ty::Str => e,
            Ty::Arr(..) => N::Fmt(b(N::Addr(b(e))), Ty::Ptr(Box::new(self.ch())), None, false),
            _ => N::Fmt(b(e), y.clone(), f.map(b), false),
        }
    }
    /// Whether struct `a` comes from `p`.
    fn based(&self, a: usize, p: usize) -> bool {
        a == p || self.structs[a].base.map_or(false, |q| self.based(q, p))
    }
    fn addr(&mut self, e: N, l: u32) -> Res<N> {
        // the address right after the end is a fair one
        let free = |p: N| match p {
            N::Idx(p, i, s) => match *i {
                N::Within(i, _) => N::Idx(p, i, s),
                i => N::Idx(p, b(i), s),
            },
            p => p,
        };
        match e {
            N::Load(p, _) if matches!(*p, N::Bits(..)) => {
                bad(l, t("Un campo de bits no tiene dirección", "A bit field has no address"))
            }
            N::Load(p, _) => Ok(N::Addr(b(free(*p)))),
            N::If(c, x, y) => Ok(N::If(c, b(self.addr(*x, l)?), b(self.addr(*y, l)?))),
            N::LdL(a, _) => Ok(N::Addr(b(N::Local(a)))),
            N::LdG(a, _) => Ok(N::Addr(b(N::Global(a)))),
            p @ (N::Local(_) | N::Global(_) | N::Fld(..) | N::Idx(..) | N::CallS(..) | N::Seq(..)) => {
                Ok(N::Addr(b(p)))
            }
            _ => bad(l, t("Aquí va una variable", "This needs a variable")),
        }
    }
    fn as_place(&self, e: N, l: u32) -> Res<N> {
        match e {
            N::Load(p, _) => Ok(*p),
            N::LdL(a, _) => Ok(N::Local(a)),
            N::LdG(a, _) => Ok(N::Global(a)),
            p @ (N::Local(_) | N::Global(_) | N::Fld(..) | N::Idx(..)) => Ok(p),
            N::C(_) => bad(
                l,
                t(
                    "Es una constante, no se le puede asignar un valor",
                    "It is a constant, so it cannot be assigned",
                ),
            ),
            _ => bad(l, t("No se le puede asignar un valor a esto", "A value cannot be assigned to this")),
        }
    }
    fn load(&self, p: N, y: &Ty) -> N {
        if matches!(y, Ty::Arr(..) | Ty::Struct(_)) {
            return p;
        }
        let k = self.ck(y);
        match p {
            N::Local(a) => N::LdL(a, k),
            N::Global(a) => N::LdG(a, k),
            p => N::Load(b(p), k),
        }
    }
    /// Complain if the name at `at` is a constant that is about to change.
    fn fixed(&self, at: usize, l: u32) -> Res<()> {
        if let Some(K::Id(n)) = self.tk.get(at).map(|k| &k.k) {
            if let Some(v) = self.lookup(n) {
                if v.ct && !matches!(inner(&v.ty), Ty::Ptr(_) | Ty::Ref(_) | Ty::Obj(_) | Ty::Fun(_)) {
                    return bad(
                        l,
                        format!(
                            "{n}: {}",
                            t(
                                "Es una constante, no se le puede asignar un valor",
                                "It is a constant, so it cannot be assigned"
                            )
                        ),
                    );
                }
            }
        }
        Ok(())
    }
    fn assign(&mut self) -> Res<E> {
        let l = self.line();
        self.depth += 1;
        if self.depth > 300 {
            return bad(l, t("La expresión es demasiado larga", "The expression is too long"));
        }
        let r = self.assign2(l);
        self.depth -= 1;
        r
    }
    fn assign2(&mut self, l: u32) -> Res<E> {
        let start = self.i;
        let (e, y) = self.cond()?;
        let K::Op(o) = *self.k() else { return Ok((e, y)) };
        let op = match o {
            "=" => None,
            "+=" => Some(Op::Add),
            "-=" => Some(Op::Sub),
            "*=" => Some(Op::Mul),
            "/=" => Some(Op::Div),
            "%=" => Some(Op::Rem),
            "&=" => Some(Op::And),
            "|=" => Some(Op::Or),
            "^=" => Some(Op::Xor),
            "<<=" => Some(Op::Shl),
            ">>=" => Some(Op::Shr),
            _ => return Ok((e, y)),
        };
        self.i += 1;
        if matches!(e, N::StrAt(..)) && op.is_none() {
            let N::StrAt(s, i) = e else { unreachable!() };
            let s = self.as_place(*s, l)?;
            let (r, ry) = self.assign()?;
            let c = self.ch();
            let r = self.conv(r, &ry, &c, l)?;
            return Ok((N::StrM(objs::str_method("setCharAt").unwrap().0, b(s), vec![*i, r]), Ty::Void));
        }
        self.fixed(start, l)?;
        let p = self.as_place(e, l)?;
        let (r, ry) = self.assign()?;
        let Some(op) = op else {
            if let (Ty::Struct(a), Ty::Struct(c)) = (&y, &ry) {
                if a == c {
                    let k = self.size_of(&y);
                    return Ok((N::Copy(b(p), b(r), k), y));
                }
            }
            if matches!(y, Ty::Arr(..)) {
                return bad(
                    l,
                    t("No se puede asignar un arreglo completo", "A whole array cannot be assigned"),
                );
            }
            if let (Ty::Obj(a), N::New(c, _)) = (&y, &r) {
                if a == c {
                    return Ok((self.set(p, r, &y), y));
                }
            }
            let r = self.conv(r, &ry, &y, l)?;
            return Ok((self.set(p, r, &y), y));
        };
        if y == Ty::Str {
            if op != Op::Add {
                return bad(l, t("A un String solo se le puede sumar", "A String only supports +="));
            }
            let r = self.text(r, &ry, None);
            return Ok((N::StrM(objs::str_method("concat").unwrap().0, b(p), vec![r]), y));
        }
        if let Ty::Ptr(x) = &y {
            let s = self.step(x) as i64;
            return match op {
                Op::Add => Ok((N::PtrOp(b(p), b(r), s), y)),
                Op::Sub => Ok((N::PtrOp(b(p), b(r), -s), y)),
                _ => bad(
                    l,
                    t(
                        "Esa operación no se puede con apuntadores",
                        "That operation does not work on pointers",
                    ),
                ),
            };
        }
        if !y.num() || !ry.num() {
            return bad(
                l,
                format!(
                    "{} {} {} {}",
                    t("No puedo operar", "Cannot combine"),
                    self.show(&y),
                    t("con", "with"),
                    self.show(&ry)
                ),
            );
        }
        let c = if matches!(op, Op::Shl | Op::Shr) { self.promote(&y) } else { self.common(&y, &ry) };
        if !c.whole() && matches!(op, Op::Rem | Op::And | Op::Or | Op::Xor | Op::Shl | Op::Shr) {
            return bad(
                l,
                t("Esa operación es solo para enteros", "That operation is only for whole numbers"),
            );
        }
        let r = wide(r, &ry, &c);
        Ok((N::Op2(b(p), op, b(r), c, y.clone()), y))
    }
    fn cond(&mut self) -> Res<E> {
        let l = self.line();
        let (c, y) = self.binary(0)?;
        if !self.eat("?") {
            return Ok((c, y));
        }
        let c = self.truthy(c, &y, l)?;
        let (p, py) = self.assign()?;
        self.need(":")?;
        let (q, qy) = self.assign()?;
        let (py2, qy2) = (decay(py.clone()), decay(qy.clone()));
        let ty = if py2 == qy2 {
            py2
        } else if py2.num() && qy2.num() {
            self.common(&py2, &qy2)
        } else if py2 == Ty::Str || qy2 == Ty::Str {
            Ty::Str
        } else if matches!(py2, Ty::Ptr(_)) {
            py2
        } else {
            qy2
        };
        let p = self.conv(p, &py, &ty, l)?;
        let q = self.conv(q, &qy, &ty, l)?;
        Ok((N::If(b(c), b(p), b(q)), ty))
    }
    fn promote(&self, y: &Ty) -> Ty {
        match y {
            Ty::Bool | Ty::Char(_) => Ty::Int(self.ib, true),
            Ty::Int(k, s) if *k < self.ib => {
                let _ = s;
                Ty::Int(self.ib, true)
            }
            y => y.clone(),
        }
    }
    fn common(&self, a: &Ty, c: &Ty) -> Ty {
        if *a == Ty::Dbl || *c == Ty::Dbl {
            return Ty::Dbl;
        }
        if *a == Ty::Flt || *c == Ty::Flt {
            return Ty::Flt;
        }
        let (a, c) = (self.promote(a), self.promote(c));
        if let (Ty::Int(x, p), Ty::Int(y, q)) = (&a, &c) {
            if x == y {
                Ty::Int(*x, *p && *q)
            } else if x > y {
                a
            } else {
                c
            }
        } else {
            a
        }
    }
    fn binary(&mut self, min: u8) -> Res<E> {
        let mut a = self.unary()?;
        let mut long = 0;
        loop {
            let l = self.line();
            let K::Op(o) = *self.k() else { break };
            long += 1;
            if long > 400 {
                return bad(l, t("La expresión es demasiado larga", "The expression is too long"));
            }
            let (pr, op) = match o {
                "||" => (1, None),
                "&&" => (2, None),
                "|" => (3, Some(Op::Or)),
                "^" => (4, Some(Op::Xor)),
                "&" => (5, Some(Op::And)),
                "==" => (6, Some(Op::Eq)),
                "!=" => (6, Some(Op::Ne)),
                "<" => (7, Some(Op::Lt)),
                "<=" => (7, Some(Op::Le)),
                ">" => (7, Some(Op::Gt)),
                ">=" => (7, Some(Op::Ge)),
                "<<" => (8, Some(Op::Shl)),
                ">>" => (8, Some(Op::Shr)),
                "+" => (9, Some(Op::Add)),
                "-" => (9, Some(Op::Sub)),
                "*" => (10, Some(Op::Mul)),
                "/" => (10, Some(Op::Div)),
                "%" => (10, Some(Op::Rem)),
                _ => break,
            };
            if pr <= min {
                break;
            }
            self.i += 1;
            let c = self.binary(pr)?;
            a = match op {
                None => {
                    let x = self.truthy(a.0, &a.1, l)?;
                    let y = self.truthy(c.0, &c.1, l)?;
                    (if o == "&&" { N::AndAnd(b(x), b(y)) } else { N::OrOr(b(x), b(y)) }, Ty::Bool)
                }
                Some(op) => self.bin(op, a, c, l)?,
            }
        }
        Ok(a)
    }
    fn bin(&mut self, op: Op, a: E, c: E, l: u32) -> Res<E> {
        use Op::*;
        let cmp = matches!(op, Eq | Ne | Lt | Le | Gt | Ge);
        if a.1 == Ty::Str || c.1 == Ty::Str {
            if op == Add {
                let x = self.text(a.0, &a.1, None);
                let y = self.text(c.0, &c.1, None);
                return Ok((N::Concat(b(x), b(y)), Ty::Str));
            }
            if cmp {
                let x = self.text(a.0, &a.1, None);
                let y = self.text(c.0, &c.1, None);
                return Ok((N::StrCmp(op, b(x), b(y)), Ty::Bool));
            }
            return bad(
                l,
                t("Esa operación no se puede con String", "That operation does not work on String"),
            );
        }
        let (ya, yc) = (decay(a.1.clone()), decay(c.1.clone()));
        let ea = if matches!(a.1, Ty::Arr(..)) { N::Addr(b(a.0)) } else { a.0 };
        let ec = if matches!(c.1, Ty::Arr(..)) { N::Addr(b(c.0)) } else { c.0 };
        match (&ya, &yc) {
            (Ty::Ptr(x), k) if k.whole() && matches!(op, Add | Sub) => {
                let s = self.step(x) as i64;
                return Ok((N::PtrAdd(b(ea), b(ec), if op == Add { s } else { -s }), ya));
            }
            (k, Ty::Ptr(x)) if k.whole() && op == Add => {
                let s = self.step(x) as i64;
                return Ok((N::PtrAdd(b(ec), b(ea), s), yc));
            }
            (Ty::Ptr(x), Ty::Ptr(_)) if op == Sub => {
                let s = self.step(x) as i64;
                return Ok((N::PtrSub(b(ea), b(ec), s), Ty::Int(self.ib, true)));
            }
            (Ty::Ptr(_) | Ty::Fun(_), _) | (_, Ty::Ptr(_) | Ty::Fun(_)) if cmp => {
                let i = Ty::Int(64, true);
                return Ok((
                    N::Bin(op, b(N::Conv(b(ea), i.clone())), b(N::Conv(b(ec), i.clone())), i),
                    Ty::Bool,
                ));
            }
            _ => {}
        }
        if !ya.num() || !yc.num() {
            return bad(
                l,
                format!(
                    "{} {} {} {}",
                    t("No puedo operar", "Cannot combine"),
                    self.show(&ya),
                    t("con", "with"),
                    self.show(&yc)
                ),
            );
        }
        let y = if matches!(op, Shl | Shr) { self.promote(&ya) } else { self.common(&ya, &yc) };
        if !y.whole() && matches!(op, Rem | And | Or | Xor | Shl | Shr) {
            return bad(
                l,
                t(
                    "Esa operación es solo para enteros (usa fmod para decimales)",
                    "That operation is only for whole numbers (use fmod for decimals)",
                ),
            );
        }
        let (ea, ec) = (wide(ea, &ya, &y), wide(ec, &yc, &y));
        let n = N::Bin(op, b(ea), b(ec), y.clone());
        let n = match fold(&n) {
            Some(v) => N::C(v),
            None => n,
        };
        Ok((n, if cmp { Ty::Bool } else { y }))
    }
    fn unary(&mut self) -> Res<E> {
        let l = self.line();
        self.depth += 1;
        if self.depth > 300 {
            return bad(l, t("La expresión es demasiado larga", "The expression is too long"));
        }
        let r = self.unary2(l);
        self.depth -= 1;
        r
    }
    fn unary2(&mut self, l: u32) -> Res<E> {
        if let K::Op(o) = *self.k() {
            match o {
                "-" | "+" | "~" => {
                    self.i += 1;
                    let (e, y) = self.unary()?;
                    if !y.num() {
                        return bad(l, t("Esto no es un número", "This is not a number"));
                    }
                    let y2 = self.promote(&y);
                    return Ok(match o {
                        "+" => (e, y2),
                        "-" => {
                            let n = N::Bin(
                                Op::Sub,
                                b(N::C(if y2.whole() { Val::I(0) } else { Val::F(-0.0) })),
                                b(e),
                                y2.clone(),
                            );
                            (fold(&n).map_or(n, N::C), y2)
                        }
                        _ => {
                            if !y2.whole() {
                                return bad(l, t("~ es solo para enteros", "~ is only for whole numbers"));
                            }
                            let n = N::Bin(Op::Xor, b(e), b(N::C(Val::I(-1))), y2.clone());
                            (fold(&n).map_or(n, N::C), y2)
                        }
                    });
                }
                "!" => {
                    self.i += 1;
                    let (e, y) = self.unary()?;
                    let e = self.truthy(e, &y, l)?;
                    return Ok((N::Not(b(e)), Ty::Bool));
                }
                "++" | "--" => {
                    self.i += 1;
                    let at = self.i;
                    let (e, y) = self.unary()?;
                    self.fixed(at, l)?;
                    let p = self.as_place(e, l)?;
                    let k = if let Ty::Ptr(x) = &y { self.step(x) as i64 } else { 1 };
                    return Ok((N::Inc(b(p), if o == "++" { k } else { -k }, false, y.clone()), y));
                }
                "*" => {
                    self.i += 1;
                    let (e, y) = self.unary()?;
                    if y.is_fun() {
                        return Ok((e, y));
                    }
                    let e2 = if matches!(y, Ty::Arr(..)) { N::Addr(b(e)) } else { e };
                    let Ty::Ptr(x) = decay(y) else {
                        return bad(l, t("* necesita un apuntador", "* needs a pointer"));
                    };
                    let p = N::Idx(b(e2), b(N::C(Val::I(0))), 0);
                    return Ok((self.load(p, &x), *x));
                }
                "&" => {
                    self.i += 1;
                    if let K::Id(n) = self.k().clone() {
                        match self.lookup(&n).cloned() {
                            None => {
                                if let Some(f) = self.func(&n) {
                                    self.i += 1;
                                    return Ok(f);
                                }
                            }
                            // a constant keeps its place even though its value is known
                            Some(v)
                                if v.k.is_some() && !matches!(self.at(1), K::Op("[" | "." | "->" | "(")) =>
                            {
                                self.i += 1;
                                return Ok((N::Addr(b(Self::place(&v.at, 0))), Ty::Ptr(Box::new(v.ty))));
                            }
                            _ => {}
                        }
                    }
                    let (e, y) = self.unary()?;
                    let n = match e {
                        N::Load(p, _) if matches!(*p, N::Reg(_) | N::RegAt(..)) => {
                            return bad(
                                l,
                                t(
                                    "No se puede tomar la dirección de un registro",
                                    "A register has no address here",
                                ),
                            )
                        }
                        e => self.addr(e, l)?,
                    };
                    return Ok((n, Ty::Ptr(Box::new(y))));
                }
                "(" => {
                    let s = self.i;
                    self.i += 1;
                    if self.is_type() {
                        let (y, ..) = self.spec()?;
                        let (y, n) = self.declarator(y)?;
                        if n.is_empty() && self.eat(")") {
                            if self.is("{") {
                                return Ok((self.filled(&y)?, y));
                            }
                            let (e, ey) = self.unary()?;
                            if y == Ty::Void {
                                return Ok((e, Ty::Void));
                            }
                            let e = self.conv(e, &ey, &y, l)?;
                            return Ok((e, y));
                        }
                        return bad(l, t("Conversión mal escrita", "Malformed cast"));
                    }
                    self.i = s
                }
                _ => {}
            }
        }
        if self.word() == "sizeof" {
            self.i += 1;
            let p = self.eat("(");
            let y = if p && self.is_type() {
                let (y, ..) = self.spec()?;
                self.declarator(y)?.0
            } else if let K::Str(s) = self.k() {
                let y = Ty::Arr(Box::new(self.ch()), s.len() + 1);
                self.i += 1;
                y
            } else if !p {
                self.unary()?.1
            } else {
                self.expr()?.1
            };
            if p {
                self.need(")")?
            }
            return Ok((
                N::C(Val::I(self.size_of(&y) as i64)),
                Ty::Int(if self.ib == 16 { 16 } else { 32 }, false),
            ));
        }
        if self.eatw("new") {
            return self.fresh(l);
        }
        let start = self.i;
        let a = self.primary()?;
        self.postfix(a, start)
    }
    /// new T, new T(values) or new T[n].
    fn fresh(&mut self, l: u32) -> Res<E> {
        self.heap = true;
        let (mut y, ..) = self.spec()?;
        while self.eat("*") {
            y = Ty::Ptr(Box::new(y))
        }
        let sz = N::C(Val::I(self.size_of(&y) as i64));
        let p = Ty::Ptr(Box::new(y.clone()));
        let at = self.alloc(&p);
        if self.eat("[") {
            let (n, ny) = self.expr()?;
            self.need("]")?;
            if !ny.whole() {
                return bad(l, t("El tamaño debe ser entero", "The size must be a whole number"));
            }
            return Ok((N::Api(B::calloc, vec![n, sz]), p));
        }
        let mut n = self.set(N::Local(at), N::Api(B::calloc, vec![N::C(Val::I(1)), sz]), &p);
        let me = |c: &Self| N::Idx(b(N::LdL(at, c.ck(&p))), b(N::C(Val::I(0))), 0);
        let a = if self.eat("(") {
            self.args(")")?
        } else if self.eat("{") {
            self.args("}")?
        } else {
            vec![]
        };
        if let Ty::Struct(s) = &y {
            if self.has_ctor(*s) {
                let e = self.construct(*s, me(self), a, l)?;
                n = N::Seq(b(n), b(e))
            } else if !a.is_empty() {
                return bad(
                    l,
                    format!("{} {}", self.show(&y), t("no tiene constructor", "has no constructor")),
                );
            }
        } else if let Some((e, ey)) = a.into_iter().next() {
            let e = self.conv(e, &ey, &y, l)?;
            n = N::Seq(b(n), b(self.set(me(self), e, &y)))
        }
        Ok((N::Seq(b(n), b(N::LdL(at, self.ck(&p)))), p))
    }
    /// A function used as a value.
    fn func(&self, n: &str) -> Option<E> {
        let f = *self.by.get(n)?.first()?;
        let q = &self.funcs[f];
        let args = q.args.iter().map(|a| a.0.clone()).collect();
        Some((N::C(Val::P(f + 1)), Ty::Fun(Rc::new(Sig { ret: q.ret.clone(), args }))))
    }
    /// A nameless value written as { … }.
    fn filled(&mut self, y: &Ty) -> Res<N> {
        let a = self.alloc(y);
        let mut v = vec![];
        self.init(y, &Place::L(a), 0, false, &mut v)?;
        let mut n = N::Clear(a, self.size_of(y));
        for x in v {
            if let St::Ex(e) = x {
                n = N::Seq(b(n), b(e))
            }
        }
        let p = self.load(N::Local(a), y);
        Ok(N::Seq(b(n), b(p)))
    }
    fn args(&mut self, end: &str) -> Res<Vec<E>> {
        let mut v = vec![];
        while !self.eat(end) {
            if !v.is_empty() {
                self.need(",")?
            }
            v.push(self.assign()?)
        }
        Ok(v)
    }
    fn obj_args(&mut self, c: Class, a: Vec<E>, l: u32) -> Res<Vec<N>> {
        let k = a.len();
        let (lo, hi) = objs::ctor(c);
        if k < lo || k > hi {
            return bad(
                l,
                format!(
                    "{} {} {}",
                    objs::name(c),
                    t("necesita estos datos:", "needs these values:"),
                    objs::ctor_help(c)
                ),
            );
        }
        if c == objs::KEYPAD {
            for (_, y) in &a[1..3] {
                if !matches!(y, Ty::Arr(e, _) | Ty::Ptr(e) if e.byte()) {
                    return bad(
                        l,
                        t(
                            "Keypad: las filas y columnas van en arreglos de byte",
                            "Keypad: rows and columns go in byte arrays",
                        ),
                    );
                }
            }
        }
        a.into_iter().map(|(e, y)| self.pass(e, &y, l)).collect()
    }
    /// Value handed to a built-in: numbers as they are, arrays and text as pointers.
    fn pass(&mut self, e: N, y: &Ty, l: u32) -> Res<N> {
        match y {
            Ty::Arr(..) | Ty::Struct(_) => self.addr(e, l),
            Ty::Void => bad(l, t("Esa función no regresa ningún valor", "That function returns no value")),
            _ => Ok(e),
        }
    }
    fn primary(&mut self) -> Res<E> {
        let l = self.line();
        let k = self.k().clone();
        self.i += 1;
        match k {
            K::Int(v, u, long) => {
                let mut bits = [self.ib, 32, 64][long.min(2) as usize];
                let big = |b: u8| if u { v >> b != 0 } else { v >> (b - 1) != 0 };
                while bits < 64 && big(bits) {
                    bits *= 2
                }
                Ok((N::C(Val::I(v as i64)), Ty::Int(bits, !u)))
            }
            K::Flt(v) => {
                let y = self.dbl();
                Ok((N::C(cast(Val::F(v), &y)), y))
            }
            K::Chr(c) => {
                let y = self.ch();
                Ok((N::C(cast(Val::I(c as i64), &y)), y))
            }
            K::Str(s) => {
                let a = match self.strs.get(&s) {
                    Some(a) => *a,
                    None => {
                        let a = self.data.len();
                        self.data.extend(s.bytes());
                        self.data.push(0);
                        self.strs.insert(s, a);
                        a
                    }
                };
                Ok((N::C(Val::P(a)), Ty::Ptr(Box::new(self.ch()))))
            }
            K::Op("(") => {
                let e = self.expr()?;
                self.need(")")?;
                Ok(e)
            }
            K::Id(n) => self.ident(n, l),
            K::End => bad(
                self.prev_line(),
                t(
                    "El programa termina a la mitad de una instrucción",
                    "The program ends in the middle of a statement",
                ),
            ),
            _ => {
                self.i -= 1;
                if self.is("[") {
                    return bad(
                        l,
                        t(
                            "Las funciones lambda [](){ } no están soportadas; escribe la función aparte y usa su nombre",
                            "Lambda functions [](){ } are not supported; write the function apart and use its name",
                        ),
                    );
                }
                bad(l, format!("{} {}", t("No esperaba", "Unexpected"), self.shown()))
            }
        }
    }
    fn ident(&mut self, n: String, l: u32) -> Res<E> {
        let int = Ty::Int(self.ib, true);
        if n == "true" || n == "false" {
            return Ok((N::C(Val::I((n == "true") as i64)), Ty::Bool));
        }
        if n == "NULL" || n == "nullptr" {
            return Ok((N::C(Val::P(0)), Ty::Ptr(Box::new(Ty::Void))));
        }
        if matches!(n.as_str(), "static_cast" | "reinterpret_cast" | "const_cast") && self.eat("<") {
            let (y, ..) = self.spec()?;
            let (y, _) = self.declarator(y)?;
            self.need(">")?;
            self.need("(")?;
            let (e, ey) = self.expr()?;
            self.need(")")?;
            let e = self.conv(e, &ey, &y, l)?;
            return Ok((e, y));
        }
        if self.eat("::") {
            let m = self.name()?;
            return self.ident(m, l);
        }
        let local = self.scopes.iter().any(|s| s.contains_key(&n));
        if let (Some(s), false) = (self.this, local) {
            let me = N::Idx(b(N::LdL(0, Ck::P(self.ptr()))), b(N::C(Val::I(0))), 0);
            if let Some(x) = self.structs[s].f.iter().find(|x| x.n == n).cloned() {
                return Ok((self.load(self.field(me, &x), &x.y), x.y));
            }
            if let (true, Some(c)) = (self.is("("), self.find_method(s, &n)) {
                self.i += 1;
                let a = self.args(")")?;
                return self.call(&c, &n, Some(N::Addr(b(me))), a, l);
            }
        }
        if let Some(v) = self.lookup(&n).cloned() {
            let y = v.ty;
            if let Some(k) = v.k {
                return Ok((N::C(k), y));
            }
            return Ok(match (&v.at, y) {
                (Place::K(c), y) => (N::C(c.clone()), y),
                (p, Ty::Ref(r)) => {
                    let at = self.load(Self::place(p, 0), &Ty::Ptr(r.clone()));
                    let q = N::Idx(b(at), b(N::C(Val::I(0))), 0);
                    (self.load(q, &r), *r)
                }
                (p, y) => (self.load(Self::place(p, 0), &y), y),
            });
        }
        if self.is("(") {
            // a call, a cast like int(x), or a constructor
            if self.types.contains_key(&n)
                || matches!(
                    n.as_str(),
                    "int" | "long" | "float" | "double" | "char" | "bool" | "unsigned" | "short"
                )
            {
                let y = match n.as_str() {
                    "int" => int,
                    "unsigned" => Ty::Int(self.ib, false),
                    "long" => Ty::Int(32, true),
                    "short" => Ty::Int(16, true),
                    "float" => Ty::Flt,
                    "double" => self.dbl(),
                    "char" => self.ch(),
                    "bool" => Ty::Bool,
                    _ => self.types[&n].clone(),
                };
                self.i += 1;
                if let Ty::Struct(s) = &y {
                    let a = self.args(")")?;
                    let at = self.alloc(&y);
                    let mut e = N::Clear(at, self.size_of(&y));
                    if !a.is_empty() || self.has_ctor(*s) {
                        e = N::Seq(b(e), b(self.construct(*s, N::Local(at), a, l)?))
                    }
                    return Ok((N::Seq(b(e), b(N::Local(at))), y));
                }
                if self.eat(")") {
                    return Ok((N::C(if y == Ty::Str { Val::S("".into()) } else { Val::I(0) }), y));
                }
                let (e, ey) = self.assign()?;
                if y == Ty::Str {
                    let f = if self.eat(",") { Some(self.assign()?.0) } else { None };
                    self.need(")")?;
                    return Ok((self.text(e, &ey, f), y));
                }
                if n == "word" && self.eat(",") {
                    // word(high, low)
                    let (c, cy) = self.assign()?;
                    self.need(")")?;
                    let hi = self.conv(e, &ey, &y, l)?;
                    let lo = self.conv(c, &cy, &Ty::Int(8, false), l)?;
                    let hi = N::Bin(Op::Shl, b(hi), b(N::C(Val::I(8))), y.clone());
                    return Ok((N::Bin(Op::Or, b(hi), b(lo), y.clone()), y));
                }
                self.need(")")?;
                let e = self.conv(e, &ey, &y, l)?;
                return Ok((e, y));
            }
            if let Some(c) = objs::class(&n) {
                self.i += 1;
                let a = self.args(")")?;
                let a = self.obj_args(c, a, l)?;
                return Ok((N::New(c, a), Ty::Obj(c)));
            }
            self.i += 1;
            if matches!(n.as_str(), "F" | "PSTR") {
                let e = self.expr()?;
                self.need(")")?;
                return Ok(e);
            }
            let a = self.args(")")?;
            if let Some(c) = self.by.get(&n).cloned() {
                return self.call(&c, &n, None, a, l);
            }
            if let Some((bi, lo, hi, ret)) =
                api::find(&n).filter(|_| self.chip.core == "esp32" || !api::esp_only(&n))
            {
                self.tasks |= api::esp_only(&n) && !n.starts_with("timer");
                if a.len() < lo || a.len() > hi {
                    return bad(
                        l,
                        format!(
                            "{n}() {} {lo}{} {} {}",
                            t("necesita", "needs"),
                            if hi > lo { format!("–{hi}") } else { String::new() },
                            t("datos y le diste", "values and got"),
                            a.len()
                        ),
                    );
                }
                let tys: Vec<Ty> = a.iter().map(|x| x.1.clone()).collect();
                let ret = match ret {
                    'v' => Ty::Void,
                    'b' => Ty::Bool,
                    'i' => int,
                    'l' => Ty::Int(32, true),
                    'u' => Ty::Int(32, false),
                    'f' => self.dbl(),
                    'p' => Ty::Ptr(Box::new(self.ch())),
                    'q' => {
                        self.heap = true;
                        Ty::Ptr(Box::new(Ty::Void))
                    }
                    _ => {
                        let mut y = Ty::Bool;
                        for x in &tys {
                            if !x.num() {
                                return bad(
                                    l,
                                    format!("{n}() {}", t("solo acepta números", "only takes numbers")),
                                );
                            }
                            y = self.common(&y, x)
                        }
                        y
                    }
                };
                let mut a = a;
                let codes = match bi {
                    B::printf => Some(1),
                    B::sprintf | B::ESP_LOGI | B::ESP_LOGW | B::ESP_LOGE => Some(2),
                    B::snprintf => Some(3),
                    _ => None,
                }
                .map(|k| self.formatted(&mut a, k, l));
                let mut v = vec![];
                for (e, y) in a {
                    v.push(self.pass(e, &y, l)?)
                }
                v.extend(codes);
                let n = N::Api(bi, v);
                return Ok((if ret.num() { N::Conv(b(n), ret.clone()) } else { n }, ret));
            }
            if let Some(w) = api::missing(&n) {
                return bad(l, format!("{n}(): {w}"));
            }
            if let Some(w) = desktop(&n) {
                return bad(l, format!("{n}(): {w}"));
            }
            let near = self.near(&n);
            return bad(l, format!("{} {n}().{near}", t("No existe la función", "There is no function")));
        }
        if let Some(f) = self.func(&n) {
            return Ok(f);
        }
        if let Some((r, y)) = crate::vm::register(self.chip, &n) {
            if !crate::vm::modeled(self.chip, r.0) && !self.notes.iter().any(|x| x.1.starts_with(&n)) {
                self.notes.push((
                    l,
                    format!(
                        "{n} {}",
                        t(
                            "se guarda, pero su periférico no se simula",
                            "is stored, but its peripheral is not simulated"
                        )
                    ),
                ))
            }
            if y == 2 {
                return Ok((N::Load(b(N::Reg(r)), Ck::B), Ty::Obj(objs::BITS)));
            }
            return Ok((
                N::Load(b(N::Reg(r)), Ck::B),
                if y == 1 { Ty::Int(16, false) } else { Ty::Int(8, false) },
            ));
        }
        if self.chip.core == "stm32" && self.is("->") {
            return bad(
                l,
                format!(
                    "{n}: {}",
                    t(
                        "de los registros del STM32 solo se simulan GPIOA, GPIOB, GPIOC, RCC y FLASH",
                        "of the STM32 registers only GPIOA, GPIOB, GPIOC, RCC and FLASH are simulated"
                    )
                ),
            );
        }
        if n.starts_with(char::is_uppercase) {
            if let Some(w) = api::missing(&n) {
                return bad(l, format!("{n}: {w}"));
            }
        }
        // B1010, the way Arduino writes binary
        if let Some(d) = n.strip_prefix('B').filter(|d| (1..=8).contains(&d.len()) && self.chip.core != "pic")
        {
            if let Ok(v) = i64::from_str_radix(d, 2) {
                return Ok((N::C(Val::I(v)), int));
            }
        }
        if api::find(&n).is_some() {
            return bad(
                l,
                format!(
                    "{n} {}: {n}(…)",
                    t("es una función y le faltan sus paréntesis", "is a function and needs its parentheses")
                ),
            );
        }
        if let Some(w) = desktop(&n) {
            return bad(l, format!("{n}: {w}"));
        }
        let near = self.near(&n);
        bad(
            l,
            if objs::class(&n).is_some() || self.types.contains_key(&n) {
                format!(
                    "{} {n} {}",
                    t("El tipo", "The type"),
                    t("está en un lugar donde va un valor", "is where a value goes")
                )
            } else {
                format!("{n} {}.{near}", t("no está declarada", "is not declared"))
            },
        )
    }
    /// Call one of the versions of a function: the one whose values fit best.
    fn call(&mut self, all: &[usize], n: &str, this: Option<N>, a: Vec<E>, l: u32) -> Res<E> {
        let skip = this.is_some() as usize;
        let mut best: Option<(u32, usize)> = None;
        for f in all {
            let ps = &self.funcs[*f].args[skip..];
            if a.len() > ps.len() || ps[a.len()..].iter().any(|p| p.2.is_none()) {
                continue;
            }
            let c = a.iter().zip(ps).try_fold(0, |s, (e, p)| Some(s + self.fit(&e.1, &p.0)?));
            if let Some(c) = c.filter(|c| best.map_or(true, |b| *c < b.0)) {
                best = Some((c, *f))
            }
        }
        let f = match best {
            Some(b) => b.1,
            None if all.len() == 1 => all[0],
            None => {
                let s: Vec<String> = a.iter().map(|e| self.show(&e.1)).collect();
                return bad(
                    l,
                    format!(
                        "{n}: {} ({})",
                        t("ninguna de sus versiones acepta", "none of its versions takes"),
                        s.join(", ")
                    ),
                );
            }
        };
        let ps = self.funcs[f].args[skip..].to_vec();
        let ret = self.funcs[f].ret.clone();
        let mut a = a;
        for p in ps.iter().skip(a.len()) {
            let Some(d) = &p.2 else { break };
            let (sv, si) =
                (std::mem::replace(&mut self.tk, Rc::new(d.clone())), std::mem::replace(&mut self.i, 0));
            let r = self.assign();
            self.tk = sv;
            self.i = si;
            a.push(r?)
        }
        if a.len() != ps.len() {
            return bad(
                l,
                format!(
                    "{n}() {} {}, {} {}",
                    t("necesita", "needs"),
                    ps.len(),
                    t("y le diste", "and got"),
                    a.len()
                ),
            );
        }
        let mut v: Vec<N> = this.into_iter().collect();
        for ((e, y), p) in a.into_iter().zip(&ps) {
            v.push(self.given(e, &y, &p.0, l)?)
        }
        Ok(self.result(N::Call(f, v), ret))
    }
    /// A value handed to a function that wants a `to`; structs go by address and are copied there.
    fn given(&mut self, e: N, y: &Ty, to: &Ty, l: u32) -> Res<N> {
        if let (Ty::Struct(x), Ty::Struct(z)) = (y, to) {
            if self.based(*x, *z) {
                return self.addr(e, l);
            }
        }
        self.conv(e, y, to, l)
    }
    fn result(&mut self, n: N, ret: Ty) -> E {
        match ret {
            Ty::Struct(_) => {
                let at = self.alloc(&ret);
                (N::CallS(b(n), at, self.size_of(&ret)), ret)
            }
            Ty::Ref(r) => (self.load(N::Idx(b(n), b(N::C(Val::I(0))), 0), &r), *r),
            y => (n, y),
        }
    }
    /// How far a value is from what a function takes; None = it cannot go there.
    fn fit(&self, from: &Ty, to: &Ty) -> Option<u32> {
        let from = &decay(from.clone());
        Some(match (from, to) {
            (a, Ty::Ref(r)) if *a == **r => 0,
            (Ty::Struct(a), Ty::Ref(r)) => match **r {
                Ty::Struct(c) if self.based(*a, c) => 1,
                _ => return None,
            },
            (_, Ty::Ref(r)) if matches!(**r, Ty::Arr(..)) => 1,
            (_, Ty::Ref(_)) => return None,
            (a, c) if a == c => 0,
            (a, c) if a.num() && c.num() => match (a.whole(), c.whole()) {
                (true, true) if self.promote(a) == *c => 1,
                (true, true) => 2,
                (false, false) => 1,
                (true, false) => 3,
                _ => 4,
            },
            (Ty::Ptr(a), Ty::Ptr(c)) if a.byte() && c.byte() || **c == Ty::Void => 1,
            (Ty::Ptr(_), Ty::Ptr(_)) => 5,
            (Ty::Fun(_), Ty::Fun(_) | Ty::Ptr(_)) | (Ty::Ptr(_), Ty::Fun(_)) => 1,
            (Ty::Ptr(a), Ty::Str) if a.byte() => 2,
            (Ty::Str, Ty::Ptr(c)) if c.byte() => 4,
            (Ty::Char(_), Ty::Str) => 5,
            (a, Ty::Str) if a.num() => 6,
            (a, Ty::Ptr(_) | Ty::Fun(_)) if a.whole() => 6,
            (Ty::Ptr(_), c) if c.whole() => 7,
            (Ty::Struct(a), Ty::Struct(c)) if self.based(*a, *c) => 1,
            _ => return None,
        })
    }
    /// The values after the text of a printf, as C hands them over: a letter for each one says its size.
    /// Also looks for the usual mix-ups between the text and its values.
    fn formatted(&mut self, a: &mut [E], k: usize, l: u32) -> N {
        let small = self.ib == 16;
        let mut s = String::new();
        for (_, y) in a.iter().skip(k) {
            s.push(match y {
                Ty::Flt | Ty::Dbl => 'f',
                Ty::Int(64, _) => '8',
                Ty::Int(32, _) => '4',
                y if y.whole() => {
                    if small {
                        '2'
                    } else {
                        '4'
                    }
                }
                Ty::Str => 's',
                _ => 'p',
            })
        }
        for (e, y) in a.iter_mut().skip(k) {
            if y.whole() {
                let to = self.promote(y);
                let v = std::mem::replace(e, N::C(Val::I(0)));
                *e = N::Conv(b(v), to)
            }
        }
        if let Some((N::C(Val::P(p)), _)) = a.get(k - 1) {
            let txt: Vec<u8> = self.data[*p..].iter().take_while(|c| **c != 0).copied().collect();
            self.check_format(&txt, &s, l)
        }
        N::C(Val::S(s.into()))
    }
    fn check_format(&mut self, f: &[u8], have: &str, l: u32) {
        let small = self.ib == 16;
        let mut want: Vec<(char, usize)> = vec![];
        let mut i = 0;
        while i < f.len() {
            if f[i] != b'%' {
                i += 1;
                continue;
            }
            i += 1;
            let mut long = 0;
            while i < f.len() && b"-+ #.*0123456789lhzjt".contains(&f[i]) {
                if f[i] == b'*' {
                    want.push(('d', 0))
                }
                long += (f[i] == b'l') as usize;
                i += 1
            }
            if i < f.len() && f[i] != b'%' {
                want.push((f[i] as char, long))
            }
            i += 1
        }
        let n = have.len();
        if want.len() != n {
            return self.hint(
                l,
                format!(
                    "{} {} {} {n}",
                    t("el texto pide", "the text asks for"),
                    want.len(),
                    t("valores con % y le diste", "values with % and got")
                ),
            );
        }
        for ((w, long), h) in want.into_iter().zip(have.chars()) {
            let d = matches!(w, 'd' | 'i' | 'u' | 'x' | 'X' | 'o' | 'c');
            let fl = matches!(w, 'f' | 'F' | 'e' | 'g' | 'E' | 'G');
            let s = if d && h == 'f' {
                format!(
                    "%{w} {}",
                    t(
                        "es para enteros; un decimal va con %f",
                        "is for whole numbers; a decimal one takes %f"
                    )
                )
            } else if fl && matches!(h, '2' | '4' | '8') {
                format!(
                    "%{w} {}",
                    t(
                        "es para decimales; un entero va con %d",
                        "is for decimal numbers; a whole one takes %d"
                    )
                )
            } else if w == 's' && matches!(h, '2' | '4' | '8' | 'f') {
                t("%s es para textos; un número va con %d o %f", "%s is for text; a number takes %d or %f")
                    .into()
            } else if w == 's' && h == 's' {
                t(
                    "a %s le va un char*: usa .c_str() en el String",
                    "%s takes a char*: use .c_str() on the String",
                )
                .into()
            } else if small && d && h == '4' && long == 0 {
                format!(
                    "%{w}: {} %l{w}",
                    t("un número de 32 bits (long) va con", "a 32-bit number (long) takes")
                )
            } else if self.chip.core == "avr" && fl {
                t(
                    "en AVR printf no escribe decimales y pone un ?; usa dtostrf() o Serial.print(x, 2)",
                    "on AVR printf does not write decimals and puts a ?; use dtostrf() or Serial.print(x, 2)",
                )
                .into()
            } else {
                continue;
            };
            self.hint(l, s)
        }
    }
    fn near(&self, n: &str) -> String {
        let low = n.to_lowercase();
        let c = self
            .globals
            .keys()
            .chain(self.by.keys().filter(|k| !k.contains("::")))
            .map(|s| -> &str { s.as_str() })
            .chain(self.scopes.iter().flat_map(|s| s.keys().map(|k| k.as_str())))
            .chain(api::names().map(|s| -> &str { s }));
        let d = |x: &str| lev(&x.to_lowercase(), &low);
        c.filter(|x| (x.len() as i32 - n.len() as i32).abs() < 3)
            .map(|x| (d(x), x))
            .filter(|x| *x.1 != *n && x.0 <= 2 && x.0 < n.len())
            .min()
            .map_or(String::new(), |x: (usize, &str)| {
                format!(" {} {}?", t("¿Quisiste decir", "Did you mean"), x.1)
                    .replace("Did", " Did")
                    .replace("  ", " ")
            })
    }
    fn postfix(&mut self, mut a: E, start: usize) -> Res<E> {
        loop {
            let l = self.line();
            let K::Op(o) = *self.k() else { return Ok(a) };
            a = match o {
                "[" => {
                    self.i += 1;
                    let (i, iy) = self.expr()?;
                    self.need("]")?;
                    if !iy.whole() {
                        return bad(l, t("El índice debe ser entero", "The index must be a whole number"));
                    }
                    match a.1 {
                        Ty::Obj(objs::EEPROM) => {
                            (N::Load(b(N::Ee(b(i))), Ck::I(1, false)), Ty::Int(8, false))
                        }
                        Ty::Arr(x, k) => {
                            let s = self.size_of(&x);
                            let i = if l > 0 { N::Within(b(i), k) } else { i };
                            let p = N::Idx(b(N::Addr(b(a.0))), b(i), s);
                            (self.load(p, &x), *x)
                        }
                        Ty::Ptr(x) if *x != Ty::Void => {
                            let s = self.size_of(&x);
                            let p = N::Idx(b(a.0), b(i), s);
                            (self.load(p, &x), *x)
                        }
                        Ty::Str => (N::StrAt(b(a.0), b(i)), self.ch()),
                        y => {
                            return bad(
                                l,
                                format!("{} {}", self.show(&y), t("no es un arreglo", "is not an array")),
                            )
                        }
                    }
                }
                "." | "->" => {
                    self.i += 1;
                    let f = self.name()?;
                    if let (true, Ty::Ptr(x)) = (o == "->", &a.1) {
                        if let Ty::Obj(c @ objs::GPIO..=objs::FLASH) = **x {
                            let Some(q) = crate::vm::field(self.chip, c, &f) else {
                                return bad(
                                    l,
                                    format!(
                                        "{} {} {f}",
                                        objs::name(c),
                                        t("no tiene el registro", "has no register")
                                    ),
                                );
                            };
                            let p = match fold(&a.0).and_then(|v| {
                                if let Val::P(v) = v {
                                    crate::vm::mmio(self.chip, v as i64, q)
                                } else {
                                    None
                                }
                            }) {
                                Some(r) => N::Reg(r),
                                None => N::RegAt(b(a.0), q),
                            };
                            a = (N::Load(b(p), Ck::B), Ty::Int(32, false));
                            continue;
                        }
                    }
                    let (e, y) = if o == "->" {
                        match a.1 {
                            Ty::Ptr(x) => (N::Idx(b(a.0), b(N::C(Val::I(0))), 0), *x),
                            y => {
                                return bad(
                                    l,
                                    format!(
                                        "{} {}",
                                        self.show(&y),
                                        t("no es un apuntador", "is not a pointer")
                                    ),
                                )
                            }
                        }
                    } else {
                        a
                    };
                    match y {
                        Ty::Struct(s) => {
                            if self.hidden(s, &f) {
                                return bad(
                                    l,
                                    format!(
                                        "{f} {} {}; {}",
                                        t("es privado en", "is private in"),
                                        self.structs[s].name,
                                        t("ponlo después de public:", "put it after public:")
                                    ),
                                );
                            }
                            if self.is("(") {
                                if let Some(c) = self.find_method(s, &f) {
                                    self.i += 1;
                                    let v = self.args(")")?;
                                    a = self.call(&c, &f, Some(N::Addr(b(e))), v, l)?;
                                    continue;
                                }
                            }
                            let Some(x) = self.structs[s].f.iter().find(|x| x.n == f).cloned() else {
                                return bad(
                                    l,
                                    format!(
                                        "{} {} {}",
                                        self.structs[s].name,
                                        if self.is("(") {
                                            t("no tiene el método", "has no method")
                                        } else {
                                            t("no tiene el campo", "has no field")
                                        },
                                        f
                                    ),
                                );
                            };
                            let p = self.field(e, &x);
                            (self.load(p, &x.y), x.y)
                        }
                        Ty::Obj(objs::BITS) => {
                            let N::Load(p, _) = e else { return bad(l, "bits?") };
                            let N::Reg(r) = *p else { return bad(l, "bits?") };
                            let Some(q) = crate::vm::bit_field(self.chip, r, &f) else {
                                return bad(
                                    l,
                                    format!(
                                        "{} {f}",
                                        t("Ese registro no tiene el bit", "That register has no bit")
                                    ),
                                );
                            };
                            (N::Load(b(N::Reg(q)), Ck::B), Ty::Int(8, false))
                        }
                        Ty::Obj(c) => {
                            let Some((m, lo, hi, r)) = objs::method(c, &f) else {
                                let who = match self.tk.get(self.i.wrapping_sub(3)).map(|k| &k.k) {
                                    Some(K::Id(n)) => n.as_str(),
                                    _ => objs::name(c),
                                };
                                let best = objs::names(c)
                                    .map(|n| (lev(&n.to_lowercase(), &f.to_lowercase()), n))
                                    .min();
                                let near = best.filter(|x| x.0 <= 2).map_or(String::new(), |x| {
                                    format!(". {} {}()?", t("¿Quisiste decir", "Did you mean"), x.1)
                                });
                                return bad(l, format!("{who} {} {f}(){near}", t("no tiene", "has no")));
                            };
                            if !self.eat("(") {
                                if r == 'k' {
                                    (N::Meth(c, m, b(e), vec![]), Ty::Int(self.ib, true))
                                } else {
                                    return bad(
                                        l,
                                        format!("{f}() {}", t("lleva paréntesis", "needs parentheses")),
                                    );
                                }
                            } else {
                                let mut v = self.args(")")?;
                                if v.len() < lo || v.len() > hi {
                                    return bad(
                                        l,
                                        format!(
                                            "{f}() {} {lo}{}",
                                            t("necesita", "needs"),
                                            if hi > lo { format!("–{hi}") } else { String::new() }
                                        ),
                                    );
                                }
                                let e = if matches!(e, N::Idx(..) | N::Fld(..) | N::Local(_) | N::Global(_)) {
                                    N::Load(b(e), Ck::I(4, true))
                                } else {
                                    e
                                };
                                let mut n = vec![];
                                if r == 't' {
                                    if !v.is_empty() {
                                        let fm = if v.len() > 1 { Some(v.pop().unwrap().0) } else { None };
                                        let (x, xy) = v.pop().unwrap();
                                        if matches!(xy, Ty::Void | Ty::Struct(_) | Ty::Obj(_)) {
                                            return bad(
                                                l,
                                                t("Eso no se puede imprimir", "That cannot be printed"),
                                            );
                                        }
                                        let mut x = self.text(x, &xy, fm);
                                        if let N::Fmt(.., p) = &mut x {
                                            *p = true
                                        }
                                        n.push(x)
                                    }
                                } else if c == objs::EEPROM && matches!(f.as_str(), "put" | "get") {
                                    let (x, xy) = v.pop().unwrap();
                                    if xy == Ty::Str {
                                        return bad(l, t("Un String no se puede guardar con put(); usa un arreglo de char", "A String cannot be stored with put(); use a char array"));
                                    }
                                    let k = self.size_of(&xy);
                                    let x = if f == "put"
                                        && matches!(x, N::C(_) | N::Conv(..) | N::Bin(..) | N::Call(..))
                                    {
                                        let at = self.alloc(&xy);
                                        N::Seq(b(self.set(N::Local(at), x, &xy)), b(N::Local(at)))
                                    } else {
                                        x
                                    };
                                    n.push(v.pop().unwrap().0);
                                    n.push(self.addr(x, l)?);
                                    n.push(N::C(Val::I(k as i64)))
                                } else {
                                    let codes =
                                        if f == "printf" { Some(self.formatted(&mut v, 1, l)) } else { None };
                                    for (x, xy) in v {
                                        n.push(self.pass(x, &xy, l)?)
                                    }
                                    n.extend(codes)
                                }
                                (
                                    N::Meth(c, m, b(e), n),
                                    match r {
                                        'f' => Ty::Flt,
                                        's' => Ty::Str,
                                        'b' => Ty::Bool,
                                        'l' => Ty::Int(32, true),
                                        'u' => Ty::Int(32, false),
                                        'c' => self.ch(),
                                        'v' => Ty::Void,
                                        _ => Ty::Int(self.ib, true),
                                    },
                                )
                            }
                        }
                        Ty::Str => {
                            let Some((m, lo, hi, r)) = objs::str_method(&f) else {
                                return bad(l, format!("String {} {f}()", t("no tiene", "has no")));
                            };
                            self.need("(")?;
                            let v = self.args(")")?;
                            if v.len() < lo || v.len() > hi {
                                return bad(l, format!("{f}() {} {lo}", t("necesita", "needs")));
                            }
                            let mut n = vec![];
                            for (x, xy) in v {
                                let raw = xy.whole() && !matches!(xy, Ty::Char(_)) || f == "setCharAt";
                                n.push(if raw || matches!(f.as_str(), "toCharArray" | "getBytes") {
                                    self.pass(x, &xy, l)?
                                } else {
                                    self.text(x, &xy, None)
                                })
                            }
                            let e = match e {
                                N::Load(p, _) => *p,
                                N::LdL(a, _) => N::Local(a),
                                N::LdG(a, _) => N::Global(a),
                                e => e,
                            };
                            (
                                N::StrM(m, b(e), n),
                                match r {
                                    'i' => Ty::Int(self.ib, true),
                                    'l' => Ty::Int(32, true),
                                    'f' => Ty::Flt,
                                    'b' => Ty::Bool,
                                    'c' => self.ch(),
                                    'p' => Ty::Ptr(Box::new(self.ch())),
                                    'v' => Ty::Void,
                                    _ => Ty::Str,
                                },
                            )
                        }
                        y => return bad(l, format!("{} {} .{f}", self.show(&y), t("no tiene", "has no"))),
                    }
                }
                "++" | "--" => {
                    self.i += 1;
                    self.fixed(start, l)?;
                    let p = self.as_place(a.0, l)?;
                    let k = if let Ty::Ptr(x) = &a.1 {
                        self.step(x) as i64
                    } else if a.1.num() {
                        1
                    } else {
                        return bad(l, t("++ y -- son para números", "++ and -- are for numbers"));
                    };
                    (N::Inc(b(p), if o == "++" { k } else { -k }, true, a.1.clone()), a.1)
                }
                "(" if a.1.is_fun() => {
                    let Ty::Fun(s) = &a.1 else { unreachable!() };
                    let s = s.clone();
                    self.i += 1;
                    let v = self.args(")")?;
                    if v.len() != s.args.len() {
                        return bad(
                            l,
                            format!(
                                "{} {}, {} {}",
                                t("Esa función necesita", "That function needs"),
                                s.args.len(),
                                t("y le diste", "and got"),
                                v.len()
                            ),
                        );
                    }
                    let mut n = vec![];
                    for ((e, y), p) in v.into_iter().zip(&s.args) {
                        n.push(self.given(e, &y, p, l)?)
                    }
                    self.result(N::CallP(b(a.0), n), s.ret.clone())
                }
                _ => return Ok(a),
            }
        }
    }
}
fn pair(o: &str) -> &'static str {
    match o {
        "(" => ")",
        "[" => "]",
        _ => "}",
    }
}
/// Things of a desktop program that a chip does not have.
fn desktop(n: &str) -> Option<&'static str> {
    Some(match n {
        "cout" | "cerr" | "endl" | "cin" => t(
            "es de C++ de escritorio; aquí se usa Serial.print() y Serial.read()",
            "belongs to desktop C++; use Serial.print() and Serial.read() here",
        ),
        "scanf" | "gets" | "fgets" | "getchar" | "getch" => t(
            "un chip no tiene teclado; lee lo que llega con Serial.parseInt() o Serial.readStringUntil()",
            "a chip has no keyboard; read what arrives with Serial.parseInt() or Serial.readStringUntil()",
        ),
        "fopen" | "fclose" | "fprintf" | "fscanf" => t("aquí no hay archivos", "there are no files here"),
        "output_high" | "output_low" | "output_toggle" | "delay_ms" | "delay_us" | "set_tris_b"
        | "setup_adc" => t(
            "es del compilador CCS; en XC8 se usa PORTBbits.RB0 = 1 y __delay_ms()",
            "belongs to the CCS compiler; XC8 takes PORTBbits.RB0 = 1 and __delay_ms()",
        ),
        "std" | "vector" => t("la librería estándar de C++ no está", "the C++ standard library is not here"),
        _ => return None,
    })
}
/// Decimal arithmetic needs to know that a 64-bit number has no sign.
fn wide(e: N, from: &Ty, to: &Ty) -> N {
    if matches!(from, Ty::Int(64, false)) && matches!(to, Ty::Flt | Ty::Dbl) {
        N::Wide(b(e))
    } else {
        e
    }
}
/// Put a value in the image of the memory.
pub fn write(m: &mut [u8], a: usize, k: Ck, v: &Val) {
    let i = match v {
        Val::I(i) => *i,
        Val::P(p) => *p as i64,
        Val::F(f) => *f as i64,
        Val::S(_) => 0,
    };
    let f = match v {
        Val::F(f) => *f,
        _ => i as f64,
    };
    match k {
        Ck::B => m[a] = (i != 0) as u8,
        Ck::I(n, _) | Ck::P(n) => m[a..a + n as usize].copy_from_slice(&i.to_le_bytes()[..n as usize]),
        Ck::F4 => m[a..a + 4].copy_from_slice(&(f as f32).to_le_bytes()),
        Ck::F8 => m[a..a + 8].copy_from_slice(&f.to_le_bytes()),
        Ck::S => {}
    }
}
/// Whether a function body always leaves with a return (or never leaves).
fn ends(s: &St) -> bool {
    fn out(s: &St) -> bool {
        match s {
            St::Break => true,
            St::Block(v) => v.iter().any(|x| out(&x.1)),
            St::If(_, a, z) => out(a) || z.as_ref().map_or(false, |z| out(z)),
            _ => false,
        }
    }
    match s {
        St::Ret(_) | St::Goto(_) => true,
        St::Block(v) => v.iter().any(|x| ends(&x.1)),
        St::If(_, a, Some(z)) => ends(a) && ends(z),
        St::While(N::C(v), b) | St::Do(b, N::C(v)) => truth(v) && !out(b),
        St::Do(b, _) => ends(b),
        St::For(_, None, _, b) => !out(b),
        St::Switch(_, c, v) => {
            c.iter().any(|c| c.0.is_none())
                && !v.iter().any(|x| out(&x.1))
                && v.last().map_or(false, |x| ends(&x.1))
        }
        _ => false,
    }
}
fn inner(y: &Ty) -> Ty {
    match y {
        Ty::Arr(e, _) => inner(e),
        y => y.clone(),
    }
}
fn decay(y: Ty) -> Ty {
    match y {
        Ty::Arr(e, _) => Ty::Ptr(e),
        y => y,
    }
}
fn lev(a: &str, c: &str) -> usize {
    let c: Vec<char> = c.chars().collect();
    let mut r: Vec<usize> = (0..=c.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut p = r[0];
        r[0] = i + 1;
        for j in 0..c.len() {
            let q = r[j + 1];
            r[j + 1] = (p + (x != c[j]) as usize).min(r[j] + 1).min(q + 1);
            p = q
        }
    }
    r[c.len()]
}
/// Convert a value to a type, wrapping whole numbers like the chip would.
pub fn cast(v: Val, y: &Ty) -> Val {
    match (v, y) {
        (Val::I(i), Ty::Char(s)) => Val::I(wrap(i, 8, *s)),
        (Val::F(f), Ty::Char(s)) => Val::I(wrap(f as i64, 8, *s)),
        (Val::P(p), Ty::Char(s)) => Val::I(wrap(p as i64, 8, *s)),
        (Val::I(i), Ty::Int(k, s)) => Val::I(wrap(i, *k, *s)),
        (Val::I(i), Ty::Bool) => Val::I((i != 0) as i64),
        (Val::I(i), Ty::Flt) => Val::F(i as f32 as f64),
        (Val::I(i), Ty::Dbl) => Val::F(i as f64),
        (Val::F(f), Ty::Int(64, false)) if f > 0.0 => Val::I(f as u64 as i64),
        (Val::F(f), Ty::Int(k, s)) => Val::I(wrap(f as i64, *k, *s)),
        (Val::F(f), Ty::Bool) => Val::I((f != 0.0) as i64),
        (Val::F(f), Ty::Flt) => Val::F(f as f32 as f64),
        (Val::P(p), Ty::Int(k, s)) => Val::I(wrap(p as i64, *k, *s)),
        (Val::P(p), Ty::Bool) => Val::I((p != 0) as i64),
        (Val::I(i), Ty::Ptr(_) | Ty::Fun(_)) => Val::P(i.max(0) as usize),
        (v, _) => v,
    }
}
fn fold(n: &N) -> Option<Val> {
    match n {
        N::C(v) => Some(v.clone()),
        N::Conv(a, y) => Some(cast(fold(a)?, y)),
        N::Bin(o, a, c, y) => arith(*o, fold(a)?, fold(c)?, y),
        N::Not(a) => Some(Val::I(!truth(&fold(a)?) as i64)),
        N::If(c, a, z) => {
            if truth(&fold(c)?) {
                fold(a)
            } else {
                fold(z)
            }
        }
        _ => None,
    }
}
pub fn truth(v: &Val) -> bool {
    match v {
        Val::I(i) => *i != 0,
        Val::F(f) => *f != 0.0,
        Val::P(p) => *p != 0,
        Val::S(s) => !s.is_empty(),
    }
}
/// Arithmetic in type `y`. None means a division by zero.
pub fn arith(o: Op, a: Val, c: Val, y: &Ty) -> Option<Val> {
    use Op::*;
    if let Ty::Int(k, s) = y {
        let (Val::I(p), Val::I(q)) = (
            cast(a, &Ty::Int(*k, *s)),
            if matches!(o, Shl | Shr) { cast(c, &Ty::Int(64, true)) } else { cast(c, &Ty::Int(*k, *s)) },
        ) else {
            return Some(Val::I(0));
        };
        let u = *k == 64 && !*s;
        let r = match o {
            Add => p.wrapping_add(q),
            Sub => p.wrapping_sub(q),
            Mul => p.wrapping_mul(q),
            Div => {
                if q == 0 {
                    return None;
                }
                if u {
                    (p as u64 / q as u64) as i64
                } else {
                    p.wrapping_div(q)
                }
            }
            Rem => {
                if q == 0 {
                    return None;
                }
                if u {
                    (p as u64 % q as u64) as i64
                } else {
                    p.wrapping_rem(q)
                }
            }
            And => p & q,
            Or => p | q,
            Xor => p ^ q,
            Shl => {
                if !(0..64).contains(&q) {
                    0
                } else {
                    p << q
                }
            }
            Shr => {
                if !(0..64).contains(&q) {
                    0
                } else if u {
                    (p as u64 >> q) as i64
                } else {
                    p >> q
                }
            }
            Eq => return Some(Val::I((p == q) as i64)),
            Ne => return Some(Val::I((p != q) as i64)),
            Lt => return Some(Val::I((if u { (p as u64) < q as u64 } else { p < q }) as i64)),
            Le => return Some(Val::I((if u { p as u64 <= q as u64 } else { p <= q }) as i64)),
            Gt => return Some(Val::I((if u { p as u64 > q as u64 } else { p > q }) as i64)),
            Ge => return Some(Val::I((if u { p as u64 >= q as u64 } else { p >= q }) as i64)),
        };
        return Some(Val::I(wrap(r, *k, *s)));
    }
    let f = |v| if let Val::F(x) = cast(v, &Ty::Dbl) { x } else { 0.0 };
    let (p, q) = (f(a), f(c));
    let r = match o {
        Add => p + q,
        Sub => p - q,
        Mul => p * q,
        Div => p / q,
        Eq => return Some(Val::I((p == q) as i64)),
        Ne => return Some(Val::I((p != q) as i64)),
        Lt => return Some(Val::I((p < q) as i64)),
        Le => return Some(Val::I((p <= q) as i64)),
        Gt => return Some(Val::I((p > q) as i64)),
        Ge => return Some(Val::I((p >= q) as i64)),
        _ => 0.0,
    };
    Some(Val::F(if *y == Ty::Flt { r as f32 as f64 } else { r }))
}
