#!/usr/bin/env python3
"""Turn datasheet figures (tools/data/*.csv) into SPICE models (crates/core/data/real_parts.txt).

    python3 tools/derive_models.py            rewrite the model file
    python3 tools/derive_models.py --check    fail if the model file is not what the tables give

The tables hold facts from datasheets; every SPICE parameter is computed here from those facts and the
textbook device equations. No maker's or library's model card is an input. docs/MODELOS.md explains the limits.

Tables: units are V, A, ohm, S unless the column name says otherwise (_pf, _ns, _ma, _us, _mhz).
A cell "100..300" is a published range and stands for its geometric mean. An empty cell leaves out whatever
depends on it. `checked` names the columns compared with the document in `source`; the others are commonly
published typical values that were not compared with a document.

Output, one part per line:  NAME|maker|kind|parameters|ratings
"""
import argparse
import csv
import math
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / 'crates/core/data/real_parts.txt'
VT = 0.025865  # thermal voltage at 27 degC, the temperature ngspice uses
VJ = 0.75      # junction potential assumed for every capacitance


def table(name):
    with open(ROOT / 'tools/data' / name, newline='', encoding='utf-8') as f:
        return [{k: number(v) for k, v in row.items()} for row in csv.DictReader(f)]


def number(s):
    """'' -> None, '100..300' -> geometric mean, '4.5' -> float, anything else unchanged."""
    if s == '':
        return None
    try:
        if '..' in s:
            a, b = map(float, s.split('..'))
            return math.sqrt(a * b)
        return float(s)
    except ValueError:
        return s


def line(r, kind, params, ratings):
    fmt = lambda pairs, sep: sep.join(f'{k}={v:.4g}' for k, v in pairs if v is not None)
    return '|'.join([r['name'], r['maker'], kind, fmt(params, ' '), fmt(ratings, ';')])


def zero_bias(c_pf, volts, m):
    """Junction capacitance at 0 V from its value at a reverse voltage: C = CJ0 / (1 + V/VJ)^M."""
    return None if c_pf is None else c_pf * 1e-12 * (1 + volts / VJ) ** m


def recovery(r):
    """Transit time from the reverse recovery time: trr = TT ln(1 + IF/IR)."""
    if r['trr_ns'] is None:
        return None
    f, b = map(float, r['if_ir'].split('/'))
    return r['trr_ns'] * 1e-9 / math.log(1 + f / b)


def diode(r):
    # I = IS exp((V - I RS) / (N VT)) through two forward points gives RS and IS; N is assumed.
    schottky = r['kind'] == 'schottky'
    n = 1.05 if schottky else 1.9
    dv, di, ratio = r['vf2'] - r['vf1'], r['if2'] - r['if1'], math.log(r['if2'] / r['if1'])
    rs = (dv - n * VT * ratio) / di
    if rs < 0:
        rs, n = 1e-3, dv / (VT * ratio)
    is_ = r['if1'] / math.exp((r['vf1'] - r['if1'] * rs) / (n * VT))
    m = 0.4
    p = [('is', is_), ('n', n), ('rs', rs), ('cjo', zero_bias(r['cj_pf'], r['cj_vr'], m)), ('vj', VJ), ('m', m),
         ('tt', recovery(r)), ('bv', 1.1 * r['vrrm']), ('ibv', 1e-4 if schottky else 1e-5)]
    if schottky:
        p += [('eg', 0.69), ('xti', 2)]
    return line(r, r['kind'], p, [('I', r['io']), ('V', r['vrrm'])])


def zener(r):
    # Reverse: V = BV + NBV VT ln(I/IBV) + I RS, so the slope at IZT is NBV VT / IZT + RS = ZZT.
    izt, n = r['izt_ma'] * 1e-3, 1.3
    rs = min(0.5, 0.2 * r['zzt'])
    is_ = r['if'] / math.exp((r['vf'] - r['if'] * rs) / (n * VT))
    p = [('is', is_), ('n', n), ('rs', rs), ('bv', r['vz'] - izt * rs), ('ibv', izt), ('nbv', max(1, (r['zzt'] - rs) * izt / VT)),
         ('cjo', zero_bias(r['cd_pf'], 0, 0.4)), ('vj', VJ), ('m', 0.4)]
    return line(r, 'zener', p, [('I', r['ptot'] / r['vz'])])


def led(r):
    # One forward point. The series resistance is taken as a tenth of VF/IF, close to published curves.
    rs = 0.1 * r['vf'] / r['if']
    is_ = r['if'] / math.exp((r['vf'] - r['if'] * rs) / (r['n'] * VT))
    p = [('is', is_), ('n', r['n']), ('rs', rs), ('cjo', zero_bias(r['cj_pf'], 0, 0.4)), ('bv', 1.1 * r['vr']), ('ibv', 1e-5)]
    return line(r, 'led', p, [('I', r['imax']), ('V', r['vr'])])


def bjt(r):
    vaf = 100 if r['type'] == 'npn' else 60
    # High injection: hFE = BF / (1 + IC/IKF). `drop` = hFE(ic2) / hFE(ic), from the listed minimums. The simple
    # formula cannot follow a steep drop, so IKF is not allowed below 2 ic: that would inflate the gain at low current.
    i1, i2, k = r['ic'], r['ic2'], r['drop']
    ikf = max((k * i2 - i1) / (1 - k), 2 * i1)
    bf = r['hfe'] * (1 + i1 / ikf) / (1 + (r['vce'] - 0.7) / vaf)
    gain = lambda i: bf / (1 + i / ikf)
    # IC = IS exp(VBE/VT) / qb, with qb = 1 + IC/IKF; a second VBE point gives the base resistance.
    is_ = r['ic_vbe'] * (1 + r['ic_vbe'] / ikf) / math.exp(r['vbe'] / VT)
    rb = 10 if r['icmax'] < 1 else 1
    if r['vbe2'] is not None:
        i = r['ic_vbe2']
        rb = max(0.05, (r['vbe2'] - VT * math.log(i * (1 + i / ikf) / is_)) * gain(i) / i)
    # What VCE(sat) leaves after the ideal transistor (BR = 4) is collector resistance.
    br, forced = 4, r['ic_sat'] / r['ib_sat']
    g = gain(r['ic_sat'])
    ideal = VT * math.log((1 + (forced + 1) / br) / max(0.05, 1 - forced / g))
    rc = max(1e-3, (r['vcesat'] - ideal) / r['ic_sat'])
    m = 0.33
    cjc, cje = zero_bias(r['cob_pf'], r['vcb'], m), zero_bias(r['cib_pf'], r['veb'], m)
    # fT = 1 / (2 pi (TF + (CJE + CJC) VT/IC)); forward bias roughly doubles CJE. High injection stretches TF by qb.
    total = 1 / (2 * math.pi * r['ft_mhz'] * 1e6)
    tf = max(0.2 * total, total - (2 * (cje or 0) + (cjc or 0)) * VT / r['ic_ft']) / (1 + r['ic_ft'] / ikf)
    tr = r['ts_ns'] * 1e-9 if r['ts_ns'] else 10 * tf
    p = [('is', is_), ('bf', bf), ('vaf', vaf), ('ikf', ikf), ('br', br), ('rb', rb), ('rc', rc), ('cjc', cjc), ('vjc', VJ), ('mjc', m),
         ('cje', cje), ('vje', VJ), ('mje', m), ('tf', tf), ('tr', tr)]
    return line(r, r['type'], p, [('Vce', r['vceo']), ('Ic', r['icmax'])])


def mosfet(r):
    # Saturation: gm = sqrt(2 KP ID). Source resistance hides part of it: gfs = gm / (1 + gm RS).
    # Triode at the RDS(on) point: ID = KP ((VGS - ID RS - VTO) V - V^2/2). What the channel does not explain is
    # split between drain (3/4) and source (1/4).
    vto, rds, i, vgs = r['vth'], r['rds'], r['id_rds'], r['vgs']

    def channel(kp, rs):
        vov = vgs - i * rs - vto
        d = vov * vov - 2 * i / kp
        return math.inf if d <= 0 else (vov - math.sqrt(d)) / i

    rest = 0.5 * rds
    for _ in range(200):
        rs = rest / 4
        gm = r['gfs'] / max(0.2, 1 - r['gfs'] * rs)
        kp = gm * gm / (2 * r['id_gfs'])
        while channel(kp, rs) > 0.6 * rds:  # a minimum gfs can contradict RDS(on); RDS(on) wins
            kp *= 1.02
        rest = 0.5 * (rest + rds - channel(kp, rs))
    pf = 1e-12
    p = [('vto', -vto if r['type'] == 'pmos' else vto), ('kp', kp), ('rd', 0.75 * rest), ('rs', 0.25 * rest), ('rg', 2), ('lambda', 0.01),
         ('cgs', (r['ciss_pf'] - r['crss_pf']) * pf), ('cgdmin', r['crss_pf'] * pf), ('cgdmax', r['ciss_pf'] * pf),
         ('cjo', zero_bias(r['coss_pf'] - r['crss_pf'], r['vds_c'], 0.5)), ('vj', VJ), ('m', 0.5),
         ('is', r['is'] / math.exp(r['vsd'] / VT)), ('tt', r['trr_ns'] and r['trr_ns'] * 1e-9 / math.log(2)), ('bv', 1.1 * r['vds']), ('ibv', 2.5e-4)]
    return line(r, r['type'], p, [('Vds', r['vds']), ('Id', r['id']), ('Ron', rds)])


def jfet(r):
    # ID = BETA (VGS - VTO)^2 in saturation, and rDS(on) = 1 / (2 BETA |VTO|).
    vp, lam = r['vgsoff'], 0.005
    beta = r['idss'] / vp ** 2 if r['idss'] else 1 / (2 * vp * r['rds'])
    if r['gos_us']:
        lam = r['gos_us'] * 1e-6 / (beta * vp ** 2)
    cgd, cgs = zero_bias(r['crss_pf'], r['vds_c'] + r['vgs_c'], 0.5), zero_bias(r['ciss_pf'] - r['crss_pf'], r['vgs_c'], 0.5)
    p = [('vto', -vp), ('beta', beta), ('lambda', lam), ('cgs', cgs), ('cgd', cgd), ('pb', VJ), ('is', 1e-14)]
    return line(r, r['type'], p, [('Vds', r['bvgss'])])


def build():
    sets = [('diodes.csv', diode), ('zeners.csv', zener), ('leds.csv', led), ('bjts.csv', bjt), ('mosfets.csv', mosfet), ('jfets.csv', jfet)]
    lines = sorted((f(r) for name, f in sets for r in table(name)), key=lambda s: s.split('|')[0])
    names = [s.split('|')[0] for s in lines]
    twice = {n for n in names if names.count(n) > 1}
    if twice:
        sys.exit(f'repeated parts: {twice}')
    return '\n'.join(lines) + '\n'


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--check', action='store_true', help='compare instead of writing')
    ap.add_argument('-o', '--out', type=pathlib.Path, default=OUT)
    a = ap.parse_args()
    text = build()
    if a.check:
        if a.out.read_text(encoding='utf-8') != text:
            sys.exit(f'{a.out} is out of date: run tools/derive_models.py')
        print('up to date')
    else:
        a.out.write_text(text, encoding='utf-8')
        print(f'{text.count(chr(10))} models written to {a.out}')


if __name__ == '__main__':
    main()
