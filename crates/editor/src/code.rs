//! Colours and completion for the C program editor.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tint {
    Plain,
    Type,
    Flow,
    Text,
    Number,
    Note,
    Call,
}

const TYPES: &[&str] = &[
    "void", "int", "long", "short", "char", "byte", "bool", "boolean", "float", "double", "unsigned",
    "signed", "const", "static", "volatile", "struct", "enum", "typedef", "String", "uint8_t", "uint16_t",
    "uint32_t", "int8_t", "int16_t", "int32_t", "uint64_t", "int64_t", "size_t", "auto", "uint",
];
const FLOW: &[&str] = &[
    "if",
    "else",
    "for",
    "while",
    "do",
    "switch",
    "case",
    "default",
    "break",
    "continue",
    "return",
    "sizeof",
    "true",
    "false",
    "NULL",
    "HIGH",
    "LOW",
    "INPUT",
    "OUTPUT",
    "INPUT_PULLUP",
];

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Split a program into coloured pieces. Joined together they give back the same text.
pub fn tint(s: &str) -> Vec<(Tint, &str)> {
    let b = s.as_bytes();
    let mut out: Vec<(Tint, &str)> = vec![];
    let mut i = 0;
    let mut start_of_line = true;
    while i < b.len() {
        let a = i;
        let x = b[i];
        let next = b.get(i + 1).copied();
        let k = if (x == b'/' && next == Some(b'/')) || (x == b'#' && start_of_line) {
            while i < b.len() && b[i] != b'\n' {
                i += 1
            }
            if x == b'#' {
                Tint::Flow
            } else {
                Tint::Note
            }
        } else if x == b'/' && next == Some(b'*') {
            i = s[i + 2..].find("*/").map_or(b.len(), |e| i + e + 4);
            Tint::Note
        } else if x == b'"' || x == b'\'' {
            i += 1;
            while i < b.len() && b[i] != x && b[i] != b'\n' {
                i += if b[i] == b'\\' { 2 } else { 1 }
            }
            i = (i + 1).min(b.len());
            if b[i - 1] == b'\n' && i - 1 > a {
                i -= 1
            }
            Tint::Text
        } else if x.is_ascii_digit() {
            while i < b.len() && (word(b[i]) || b[i] == b'.') {
                i += 1
            }
            Tint::Number
        } else if word(x) {
            while i < b.len() && word(b[i]) {
                i += 1
            }
            match &s[a..i] {
                w if TYPES.contains(&w) => Tint::Type,
                w if FLOW.contains(&w) => Tint::Flow,
                _ if b.get(i) == Some(&b'(') => Tint::Call,
                _ => Tint::Plain,
            }
        } else {
            i += 1;
            Tint::Plain
        };
        while !s.is_char_boundary(i) {
            i += 1
        }
        start_of_line = match s[a..i].rfind('\n') {
            Some(n) => s[a + n + 1..i].trim().is_empty(),
            None => start_of_line && s[a..i].trim().is_empty(),
        };
        out.push((k, &s[a..i]))
    }
    out
}

/// Start of the word that ends at byte `at`.
pub fn word_start(s: &str, at: usize) -> usize {
    let b = s.as_bytes();
    let mut i = at;
    while i > 0 && word(b[i - 1]) {
        i -= 1
    }
    i
}

/// Ways to finish the word before byte `at`: names in the program first, then the library.
pub fn complete(s: &str, at: usize) -> Vec<String> {
    let w = &s[word_start(s, at)..at];
    if w.len() < 2 || s.as_bytes().get(at).map_or(false, |b| word(*b)) || w.as_bytes()[0].is_ascii_digit() {
        return vec![];
    }
    let low = w.to_lowercase();
    let own =
        s.split(|c: char| !c.is_ascii() || !word(c as u8)).filter(|x| x.starts_with(w)).map(String::from);
    let lib = cs_mcu::api::names()
        .chain(TYPES.iter().copied())
        .chain(FLOW.iter().copied())
        .filter(|x| x.to_lowercase().starts_with(&low))
        .map(String::from);
    let mut out: Vec<String> = vec![];
    for x in own.chain(lib) {
        if x.len() > w.len() && !out.contains(&x) {
            out.push(x)
        }
        if out.len() == 7 {
            break;
        }
    }
    out
}

/// Spaces a new line needs after the text before byte `at`.
pub fn indent(s: &str, at: usize) -> String {
    let line = s[..at].rsplit('\n').next().unwrap_or("");
    let mut n: String = line.chars().take_while(|c| *c == ' ').collect();
    if line.trim_end().ends_with('{') {
        n += "  "
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pieces_give_back_the_text() {
        let s = "#include <x>\nint á = 5; // nota\n  #define A 'b'\nchar *p = \"sin cerrar\nvoid f(){ /* x */ g(1.5f); }\n/* abierto";
        assert_eq!(tint(s).iter().map(|x| x.1).collect::<String>(), s);
        assert!(tint(s).contains(&(Tint::Call, "g")));
        assert!(tint(s).contains(&(Tint::Flow, "#define A 'b'")));
    }
    #[test]
    fn completes_own_names_first() {
        let s = "int contador; void loop(){ cont";
        assert_eq!(complete(s, s.len())[0], "contador");
        assert!(complete("digitalW", 8).contains(&"digitalWrite".to_string()));
        assert!(complete("x = 12", 6).is_empty());
    }
    #[test]
    fn indents_after_a_brace() {
        assert_eq!(indent("  if (x) {", 10), "    ");
    }
}
