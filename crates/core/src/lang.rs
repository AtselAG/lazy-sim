//! The language of the interface. Every text is written in the code in Spanish and English, `t("es", "en")`;
//! the other languages are tables that go from the English text to theirs (`data/lang/*.tsv`). A line without a tab is a comment.
use std::{cell::Cell, collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Es,
    De,
    Fr,
    Ru,
    Zh,
}
/// Language, its code, and its own name for itself.
pub const LANGS: [(Lang, &str, &str); 6] = [
    (Lang::En, "en", "English"),
    (Lang::Es, "es", "Español"),
    (Lang::De, "de", "Deutsch"),
    (Lang::Fr, "fr", "Français"),
    (Lang::Ru, "ru", "Русский"),
    (Lang::Zh, "zh", "中文"),
];
impl Lang {
    pub fn code(self) -> &'static str {
        LANGS[self as usize].1
    }
    /// From a code such as `de`, `de-AT` or `zh_CN`. English when there is no such language here.
    pub fn from(code: &str) -> Lang {
        let c = code.split(['-', '_']).next().unwrap_or("").to_lowercase();
        LANGS.iter().find(|l| l.1 == c).map_or(Lang::En, |l| l.0)
    }
    /// The table of this language; `None` for the two that are in the code.
    pub fn table(self) -> Option<&'static HashMap<String, String>> {
        static ALL: [OnceLock<HashMap<String, String>>; 4] =
            [OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new()];
        let (k, text) = match self {
            Lang::En | Lang::Es => return None,
            Lang::De => (0, include_str!("../data/lang/de.tsv")),
            Lang::Fr => (1, include_str!("../data/lang/fr.tsv")),
            Lang::Ru => (2, include_str!("../data/lang/ru.tsv")),
            Lang::Zh => (3, include_str!("../data/lang/zh.tsv")),
        };
        Some(ALL[k].get_or_init(|| {
            let line = |s: &str| s.replace("\\n", "\n");
            text.lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (line(a), line(b))).collect()
        }))
    }
}

thread_local! { static NOW: Cell<Lang> = const { Cell::new(Lang::Es) }; }
pub fn set_lang(l: Lang) {
    NOW.with(|n| n.set(l))
}
pub fn lang() -> Lang {
    NOW.with(|n| n.get())
}
/// Pick the text for the current language. One that is not translated yet comes out in English.
pub fn t<'a>(es: &'a str, en: &'a str) -> &'a str {
    match lang() {
        Lang::Es => es,
        l => l.table().and_then(|m| m.get(en)).map_or(en, |s| s.as_str()),
    }
}
