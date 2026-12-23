//! `cs-cli run circuit.json` prints a report; `cs-cli netlist circuit.json` the SPICE deck; `cs-cli examples` lists them.
use cs_core::{
    doc::Doc,
    examples, export,
    res::At,
    util::{set_lang, Lang},
};
fn load(a: &str) -> Doc {
    if let Some(e) = examples::all().into_iter().find(|e| e.id == a) {
        return e.doc;
    }
    let s = std::fs::read_to_string(a).unwrap_or_else(|e| {
        eprintln!("{a}: {e}");
        std::process::exit(1)
    });
    match cs_editor::file::read(&s) {
        Ok((_, d)) => d,
        Err(e) => {
            eprintln!("{a}: {e:?}");
            std::process::exit(1)
        }
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    set_lang(Lang::from(&std::env::var("CS_LANG").unwrap_or("es".into())));
    match a.iter().map(|s| s.as_str()).collect::<Vec<_>>()[..] {
        ["examples"] => {
            for e in examples::all() {
                println!("{:10} {}: {}", e.id, e.name(), e.note())
            }
        }
        ["netlist", f] => println!("{}", export::netlist(&load(f))),
        ["deck", f] => println!("{}", cs_cli::Engine::new().tran(&load(f)).netlist),
        ["json", f] => println!("{}", serde_json::to_string(&load(f)).unwrap()),
        ["svg", f] => println!("{}", export::svg(&load(f))),
        ["run", f] => {
            let d = load(f);
            let o = cs_cli::Engine::new().tran(&d);
            if !o.err.is_empty() {
                println!("ERROR {}\n{}", o.err, o.log.join("\n"));
                std::process::exit(2)
            }
            println!("{:.0} ms, {} pass(es)", o.ms, o.passes);
            for i in &o.issues {
                println!("{:?} {} {}", i.level, i.id, i.text)
            }
            for (id, c) in &o.chips {
                for (t, s) in c.serial.iter().take(20) {
                    println!("{id} [{t:.4}] {s}")
                }
            }
            if let Some(r) = &o.res {
                for p in &d.comps {
                    if let Some(at) = At::new(r, p, r.end * 0.999) {
                        println!(
                            "{:5} {}",
                            p.id,
                            (at.d.info)(p, &at)
                                .iter()
                                .map(|x| format!("{} = {}", x.0, x.1))
                                .collect::<Vec<_>>()
                                .join("; ")
                        )
                    }
                }
            }
        }
        _ => {
            eprintln!("cs-cli examples | run <file or example> | netlist <…> | svg <…>");
            std::process::exit(1)
        }
    }
}
