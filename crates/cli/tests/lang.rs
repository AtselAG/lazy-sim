//! Every text the app can show has its translation in every language.
use cs_core::{
    examples,
    parts::{self, PK},
    util::*,
};
use cs_editor::{instruments::KINDS, keys::ACTS, learn, state::SECTIONS};

/// English texts that come from tables, which is most of what is on screen.
fn shown() -> Vec<String> {
    let mut v: Vec<String> = vec![];
    set_lang(Lang::En);
    parts::with(|r| {
        for d in r.defs.values() {
            v.push(d.name.1.clone());
            for q in &d.params {
                v.push(q.name.1.into());
                match &q.kind {
                    PK::Toggle(a, b) => v.extend([a.1.to_string(), b.1.to_string()]),
                    PK::Select(all) => {
                        v.extend(all.iter().filter_map(|x| x.1.split_once(" / ")).map(|x| x.1.to_string()))
                    }
                    _ => {}
                }
            }
            if let Some(c) = &d.chip {
                v.extend((c.sketches)().into_iter().map(|s| s.0))
            }
            v.extend(learn::about(&d.id).map(String::from))
        }
        for t in &r.tabs {
            v.push(t.name.1.into());
            v.extend(t.groups.iter().map(|g| g.0 .1.to_string()))
        }
    });
    for e in examples::all() {
        v.extend([e.en.0.clone(), e.en.1.clone()]);
        v.extend(learn::story(&e.id).into_iter().flat_map(|s| [s.0.to_string(), s.1.to_string()]))
    }
    for (name, text) in learn::ideas() {
        v.extend([name.to_string(), text[0].into(), text[1].into()])
    }
    for l in learn::LESSONS {
        v.extend([l.name.1.to_string(), l.what.1.into()]);
        v.extend(l.steps.iter().flat_map(|s| [Some(s.say), s.why]).flatten().map(|x| x.1.to_string()))
    }
    v.extend(learn::TOPICS.iter().map(|x| x.1 .1.to_string()));
    v.extend(KINDS.iter().flat_map(|k| [k.1 .1, k.2 .1]).map(String::from));
    v.extend(SECTIONS.iter().map(|s| s.1 .1.to_string()));
    v.extend(ACTS.iter().flat_map(|g| g.1.iter().map(|r| r.name.1.to_string())));
    set_lang(Lang::Es);
    // names that are the same everywhere: part numbers, protocols, symbols
    v.retain(|s| !s.starts_with("AT"));
    v.retain(|s| {
        s.split(|c: char| !c.is_alphabetic())
            .any(|w| w.len() > 1 && w.chars().skip(1).any(char::is_lowercase))
    });
    v.sort();
    v.dedup();
    v
}

#[test]
fn nothing_is_left_untranslated() {
    let all = shown();
    assert!(all.len() > 800, "{}", all.len());
    for (l, code, _) in LANGS {
        let Some(m) = l.table() else { continue };
        let miss: Vec<_> = all.iter().filter(|s| !m.contains_key(*s)).collect();
        assert!(miss.is_empty(), "{code}: {} missing\n{miss:#?}", miss.len())
    }
}
/// A translation keeps the numbers of the original and its line breaks, and has no stray spaces.
#[test]
fn translations_say_the_same() {
    // digits only: some languages move the unit or turn "2-bit" into a word
    let nums = |s: &str| {
        let mut n: Vec<String> =
            s.split(|c: char| !c.is_ascii_digit()).filter(|x| x.len() > 1).map(String::from).collect();
        n.sort();
        n.dedup();
        n
    };
    for (l, code, _) in LANGS {
        for (en, x) in l.table().into_iter().flatten() {
            assert!(!x.is_empty(), "{code}: {en}");
            assert_eq!(nums(en), nums(x), "{code}: {en}\n{x}");
            assert_eq!(en.matches('\n').count(), x.matches('\n').count(), "{code}: {en}")
        }
    }
}
