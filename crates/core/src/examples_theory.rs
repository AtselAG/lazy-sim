//! Example circuits for circuit theory, measurements and industrial control.
use crate::{
    doc::*,
    examples::{Example, B},
};
/// A cable drawn through these corners.
fn run(b: &mut B, p: &[Pt]) {
    let mut n = b.d.wires.iter().map(|w| w.id).max().unwrap_or(0);
    b.d.wires.extend(crate::route::to_wires(p, 0, &mut n))
}
fn draw(b: &mut B, l: &[&[Pt]]) {
    for p in l {
        run(b, p)
    }
}
pub fn list() -> Vec<Example> {
    let mut v = vec![];
    let mut b = B::new("10m");
    b.p("vdc", 4, 10, 1, &[("v", "12")]);
    b.p("resistor", 9, 6, 0, &[("r", "1k")]);
    b.p("resistor", 14, 10, 1, &[("r", "1.5k")]);
    b.p("resistor", 19, 6, 0, &[("r", "3k")]);
    b.p("vdc", 24, 10, 1, &[("v", "9")]);
    b.p("ground", 14, 14, 0, &[]);
    draw(
        &mut b,
        &[
            &[(4, 8), (4, 6), (7, 6)],
            &[(11, 6), (14, 6)],
            &[(14, 6), (17, 6)],
            &[(14, 6), (14, 8)],
            &[(21, 6), (24, 6), (24, 8)],
            &[(4, 12), (4, 14), (14, 14)],
            &[(14, 12), (14, 14)],
            &[(24, 12), (24, 14), (14, 14)],
        ],
    );
    v.push(b.done(
        "mesh2",
        "analog",
        (
            "Dos mallas con dos fuentes",
            "Superposición: V1 aporta 6 V y V2 aporta 1.5 V a la resistencia de en medio",
        ),
        ("Two meshes, two sources", "Superposition: V1 gives 6 V and V2 gives 1.5 V to the middle resistor"),
    ));
    let mut b = B::new("10m");
    b.p("vdc", 4, 10, 1, &[("v", "12")]);
    b.p("resistor", 9, 6, 0, &[("r", "3k")]);
    b.p("resistor", 14, 10, 1, &[("r", "6k")]);
    b.p("resistor", 19, 6, 0, &[("r", "1k")]);
    b.p("resistor", 24, 10, 1, &[("r", "1k")]);
    b.p("ground", 14, 14, 0, &[]);
    draw(
        &mut b,
        &[
            &[(4, 8), (4, 6), (7, 6)],
            &[(11, 6), (14, 6)],
            &[(14, 6), (17, 6)],
            &[(14, 6), (14, 8)],
            &[(21, 6), (24, 6), (24, 8)],
            &[(4, 12), (4, 14), (14, 14)],
            &[(14, 12), (14, 14)],
            &[(24, 12), (24, 14), (14, 14)],
        ],
    );
    v.push(b.done(
        "thevenin",
        "analog",
        (
            "Thévenin con carga",
            "R4 es la carga: ve 8 V detrás de 3 kΩ, así que la potencia es máxima con 3 kΩ",
        ),
        ("Thévenin with a load", "R4 is the load: it sees 8 V behind 3 kΩ, so power peaks at 3 kΩ"),
    ));
    let mut b = B::new("10m");
    b.p("vdc", 4, 11, 1, &[("v", "10")]);
    b.p("resistor", 11, 7, 1, &[("r", "1k")]);
    b.p("resistor", 11, 15, 1, &[("r", "2k")]);
    b.p("resistor", 21, 7, 1, &[("r", "1k")]);
    b.p("resistor", 21, 15, 1, &[("r", "2.2k")]);
    b.p("voltmeter", 16, 11, 0, &[]);
    b.p("ground", 11, 19, 0, &[]);
    draw(
        &mut b,
        &[
            &[(4, 9), (4, 4), (11, 4)],
            &[(11, 4), (11, 5)],
            &[(11, 4), (21, 4), (21, 5)],
            &[(11, 9), (11, 11)],
            &[(11, 11), (11, 13)],
            &[(11, 11), (14, 11)],
            &[(18, 11), (21, 11)],
            &[(21, 9), (21, 11)],
            &[(21, 11), (21, 13)],
            &[(4, 13), (4, 19), (11, 19)],
            &[(11, 17), (11, 19)],
            &[(21, 17), (21, 19), (11, 19)],
        ],
    );
    v.push(b.done(
        "wheatstone",
        "analog",
        ("Puente de Wheatstone", "Pon R4 en 2 kΩ y el voltímetro marca cero: el puente queda en equilibrio"),
        ("Wheatstone bridge", "Set R4 to 2 kΩ and the voltmeter reads zero: the bridge is balanced"),
    ));
    let mut b = B::new("10m");
    b.p("vac", 4, 10, 1, &[("amp", "1"), ("f", "1.5915k")]);
    b.p("resistor", 9, 6, 0, &[("r", "10")]);
    b.p("inductor", 15, 6, 0, &[("l", "10m")]);
    b.p("capacitor", 20, 10, 1, &[("c", "1u")]);
    b.p("ground", 4, 14, 0, &[]);
    b.p("testpoint", 20, 6, 0, &[("name", "salida")]);
    draw(
        &mut b,
        &[
            &[(4, 8), (4, 6), (7, 6)],
            &[(11, 6), (13, 6)],
            &[(17, 6), (20, 6)],
            &[(20, 6), (20, 8)],
            &[(4, 12), (4, 14)],
            &[(20, 12), (20, 14), (4, 14)],
        ],
    );
    v.push(b.done(
        "resonance",
        "analog",
        (
            "Resonancia RLC en serie",
            "A 1.59 kHz el capacitor llega a 10 veces el voltaje de la fuente (Q = 10)",
        ),
        ("Series RLC resonance", "At 1.59 kHz the capacitor reaches 10 times the source voltage (Q = 10)"),
    ));
    let mut b = B::new("100m");
    b.p("vac", 4, 13, 1, &[("amp", "179.6"), ("f", "60")]);
    b.p("resistor", 12, 10, 1, &[("r", "30"), ("pw", "500")]);
    b.p("inductor", 12, 16, 1, &[("l", "106.1m")]);
    b.p("switch", 20, 10, 1, &[("closed", "false")]);
    b.p("capacitor", 20, 16, 1, &[("c", "32u"), ("esr", "0.5"), ("vmax", "250")]);
    b.p("ground", 4, 20, 0, &[]);
    draw(
        &mut b,
        &[
            &[(4, 11), (4, 6), (12, 6)],
            &[(12, 6), (12, 8)],
            &[(12, 6), (20, 6), (20, 8)],
            &[(12, 12), (12, 14)],
            &[(20, 12), (20, 14)],
            &[(4, 15), (4, 20)],
            &[(4, 20), (12, 20)],
            &[(12, 18), (12, 20)],
            &[(12, 20), (20, 20), (20, 18)],
        ],
    );
    v.push(b.done(
        "pfactor",
        "analog",
        ("Factor de potencia", "Carga con factor 0.6; cierra el interruptor y el capacitor lo sube a 0.95"),
        ("Power factor", "A load with factor 0.6; close the switch and the capacitor raises it to 0.95"),
    ));
    let mut b = B::new("3");
    b.p("vdc", 4, 13, 1, &[("v", "24")]);
    b.p("pbnc", 12, 7, 1, &[]);
    b.p("pbno", 12, 14, 1, &[]);
    b.p("contactor", 26, 13, 0, &[]);
    b.p("pilot", 24, 21, 1, &[("color", "green")]);
    b.p("pilot", 32, 21, 1, &[("color", "red")]);
    b.p("ground", 4, 25, 0, &[]);
    draw(
        &mut b,
        &[
            &[(4, 11), (4, 4), (12, 4)],
            &[(12, 4), (12, 5)],
            &[(12, 4), (24, 4)],
            &[(24, 4), (24, 10)],
            &[(24, 4), (32, 4), (32, 10)],
            &[(12, 9), (12, 12)],
            &[(12, 9), (30, 9), (30, 10)],
            &[(12, 16), (12, 18), (17, 18)],
            &[(17, 18), (17, 10), (21, 10)],
            &[(17, 18), (30, 18), (30, 16)],
            &[(24, 16), (24, 19)],
            &[(32, 16), (32, 19)],
            &[(4, 15), (4, 25)],
            &[(4, 25), (21, 25)],
            &[(21, 16), (21, 25)],
            &[(21, 25), (24, 25)],
            &[(24, 23), (24, 25)],
            &[(24, 25), (32, 25), (32, 23)],
        ],
    );
    v.push(b.done(
        "startstop",
        "auto",
        (
            "Arranque y paro con autorretención",
            "Presiona el pulsador verde: el contacto 13-14 mantiene la bobina. El rojo la suelta",
        ),
        (
            "Start/stop with self-holding",
            "Press the green button: contact 13-14 keeps the coil on. The red one releases it",
        ),
    ));
    let mut b = B::new("3");
    b.p("vdc", 4, 13, 1, &[("v", "24")]);
    b.p("estop", 12, 7, 1, &[]);
    b.p("limitsw", 12, 14, 1, &[("hit", "true")]);
    b.p("tonrelay", 20, 21, 0, &[("t", "1")]);
    b.p("pilot", 20, 13, 1, &[("color", "yellow")]);
    b.p("contactor", 33, 13, 0, &[]);
    b.p("pilot", 31, 21, 1, &[("color", "green")]);
    b.p("ground", 4, 28, 0, &[]);
    draw(
        &mut b,
        &[
            &[(4, 11), (4, 4), (12, 4)],
            &[(12, 4), (12, 5)],
            &[(12, 4), (31, 4), (31, 10)],
            &[(12, 9), (12, 12)],
            &[(12, 16), (12, 18), (17, 18)],
            &[(4, 15), (4, 28)],
            &[(4, 28), (17, 28)],
            &[(17, 24), (17, 28)],
            &[(17, 28), (21, 28)],
            &[(21, 24), (21, 28)],
            &[(20, 15), (20, 18)],
            &[(12, 11), (20, 11)],
            &[(22, 18), (22, 16), (28, 16)],
            &[(12, 11), (15, 11)],
            &[(20, 11), (24, 11), (24, 10), (28, 10)],
            &[(21, 28), (31, 28), (31, 23)],
            &[(31, 16), (31, 19)],
        ],
    );
    v.push(b.done(
        "delaystart",
        "auto",
        (
            "Arranque con retardo",
            "El temporizador cuenta 1 s (luz amarilla) y luego mete el contactor (luz verde)",
        ),
        ("Delayed start", "The timer counts 1 s (yellow lamp), then pulls the contactor in (green lamp)"),
    ));
    let mut b = B::new("100m");
    b.p("src3", 6, 10, 0, &[]);
    b.p("ammeter", 15, 7, 0, &[]);
    b.p("motor3", 26, 17, 0, &[]);
    b.p("ground", 12, 15, 0, &[]);
    draw(
        &mut b,
        &[
            &[(9, 7), (13, 7)],
            &[(17, 7), (24, 7), (24, 14)],
            &[(9, 9), (26, 9), (26, 14)],
            &[(9, 11), (28, 11), (28, 14)],
            &[(9, 13), (12, 13), (12, 15)],
        ],
    );
    v.push(b.done(
        "star3",
        "auto",
        ("Carga trifásica en estrella", "Tres corrientes iguales a 120°: el neutro no hace falta"),
        ("Three-phase star load", "Three equal currents 120° apart: no neutral is needed"),
    ));
    v
}
