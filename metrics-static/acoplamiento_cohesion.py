"""CBO (Chidamber & Kemerer) y LCOM4 (Hitz & Montazeri) adaptados a Rust.

En Rust no hay clases: la unidad de encapsulamiento es el módulo (archivo .rs)
con sus funciones e `impl`. Por eso:

  - CBO(m)  = |{módulos del crate acoplados con m}|, contando ambos sentidos
              (m usa al otro módulo, o el otro módulo usa a m), como en CK.
              Ce = acoplamiento eferente (los que m usa), Ca = aferente.
  - LCOM4(m)= número de componentes conexas del grafo cuyos nodos son las
              funciones de m y cuyas aristas unen dos funciones si una llama a
              la otra o si ambas leen la misma sección de configuración
              (`config().<seccion>`) o el mismo item a nivel de módulo
              (const/static). LCOM4 = 1 es cohesión ideal; > 1 sugiere que el
              módulo agrupa responsabilidades separables.

uso: python3 acoplamiento_cohesion.py <raiz_del_crate> [módulos...]
"""
import json, os, re, sys
from collections import defaultdict

ROOT = sys.argv[1] if len(sys.argv) > 1 else "."
SCOPE = sys.argv[2:] or ["src/dimensions", "src/elo", "src/shared/formulas"]

def modpath(f):
    rel = os.path.relpath(f, os.path.join(ROOT, "src"))[:-3]
    parts = rel.split(os.sep)
    if parts[-1] == "mod":
        parts = parts[:-1]
    return "::".join(parts) if parts != ["lib"] else "crate"

files = [os.path.join(d, f) for d, _, fs in os.walk(os.path.join(ROOT, "src")) for f in fs if f.endswith(".rs")]
mods = {modpath(f): f for f in files}

def strip_comments(src):
    src = re.sub(r"//[^\n]*", "", src)
    return re.sub(r"/\*.*?\*/", "", src, flags=re.S)

def refs(src, me):
    """Módulos del crate referenciados por `use crate::...` o rutas `crate::...`."""
    out = set()
    for m in re.finditer(r"crate::([a-zA-Z_][\w:]*)", src):
        path = m.group(1).split("::")
        for k in range(len(path), 0, -1):
            cand = "::".join(path[:k])
            if cand in mods and cand != me:
                out.add(cand); break
    # `use super::x` y `use crate::{a::{b, c}}` (grupos)
    for g in re.finditer(r"use crate::([\w:]*)\{([^;]*)\};", src, flags=re.S):
        base = [p for p in g.group(1).split("::") if p]
        for item in re.split(r"[,{}\s]+", g.group(2)):
            path = base + [p for p in item.split("::") if p]
            for k in range(len(path), 0, -1):
                cand = "::".join(path[:k])
                if cand in mods and cand != me:
                    out.add(cand); break
    # Alias: `use crate::dimensions;` y luego `dimensions::academic::process(...)`;
    # también `use super::x` dentro del mismo árbol.
    aliases = {}
    for a in re.finditer(r"use crate::([\w:]+?)(?:::\{|;)", src):
        path = a.group(1).split("::")
        aliases[path[-1]] = path
    parent_path = me.split("::")[:-1]
    for a in re.finditer(r"use super::(\w+)", src):
        aliases.setdefault(a.group(1), parent_path + [a.group(1)])
        cand = "::".join(parent_path + [a.group(1)])
        if cand in mods and cand != me:
            out.add(cand)
    for name, base in aliases.items():
        for u in re.finditer(rf"(?<![\w:]){name}::([\w:]+)", src):
            path = base + u.group(1).split("::")
            for k in range(len(path), 0, -1):
                cand = "::".join(path[:k])
                if cand in mods and cand != me:
                    out.add(cand); break
    return out

eff = {m: refs(strip_comments(open(f).read()), m) for m, f in mods.items()}
aff = defaultdict(set)
for m, rs in eff.items():
    for r in rs:
        aff[r].add(m)

def functions(src):
    """Devuelve {nombre: cuerpo} de cada `fn` (incluidas las de bloques impl)."""
    out = {}
    for m in re.finditer(r"\bfn\s+(\w+)\s*(?:<[^>]*>)?\s*\(", src):
        i = src.find("{", m.end())
        semi = src.find(";", m.end())
        if i == -1 or (semi != -1 and semi < i and "->" not in src[m.end():semi] and ")" in src[m.end():semi]):
            continue
        depth, j = 0, i
        while j < len(src):
            if src[j] == "{": depth += 1
            elif src[j] == "}":
                depth -= 1
                if depth == 0: break
            j += 1
        out[m.group(1)] = src[i:j + 1]
    return out

def lcom4(src):
    src = strip_comments(src)
    src = re.sub(r"#\[cfg\(test\)\].*", "", src, flags=re.S)
    fns = functions(src)
    items = set(re.findall(r"^\s*(?:pub\s+)?(?:const|static)\s+(\w+)", src, flags=re.M))
    names = list(fns)
    parent = {n: n for n in names}
    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]; x = parent[x]
        return x
    def union(a, b): parent[find(a)] = find(b)
    res = {n: set(re.findall(r"config\(\)\s*\.(\w+)", b)) | {it for it in items if re.search(rf"\b{it}\b", b)} for n, b in fns.items()}
    for a in names:
        for b in names:
            if a != b and (re.search(rf"\b{b}\s*\(", fns[a]) or (res[a] & res[b])):
                union(a, b)
    comps = defaultdict(list)
    for n in names: comps[find(n)].append(n)
    return len(comps) if names else 0, len(names), sorted(comps.values(), key=len, reverse=True)

rows = []
for m, f in sorted(mods.items()):
    rel = os.path.relpath(f, ROOT)
    if not any(rel.startswith(s) for s in SCOPE) or m.endswith(("dimensions", "elo", "formulas")):
        continue
    l, n, comps = lcom4(open(f).read())
    cbo = eff[m] | aff[m]
    rows.append(dict(modulo=m, archivo=rel, funciones=n, Ce=len(eff[m]), Ca=len(aff[m]), CBO=len(cbo),
                     usa=sorted(eff[m]), usado_por=sorted(aff[m]), LCOM4=l, componentes=comps))

print(f"{'módulo':40} {'fn':>3} {'Ce':>3} {'Ca':>3} {'CBO':>4} {'LCOM4':>6}")
for r in rows:
    print(f"{r['modulo']:40} {r['funciones']:>3} {r['Ce']:>3} {r['Ca']:>3} {r['CBO']:>4} {r['LCOM4']:>6}")
json.dump(rows, open("acoplamiento_cohesion.json", "w"), indent=1, ensure_ascii=False)
