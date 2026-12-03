"""Genera las gráficas antes/después a partir de los JSON de resultados.
uso: python3 graficar.py   (desde tests-performance/results)"""
import json
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

ANTES, DESPUES = "#f47230", "#257de0"
TXT, TXT2, GRID = "#191919", "#666666", "#e6e6e6"

def pct(v, q):
    v = sorted(v)
    return v[min(len(v) - 1, int(q * len(v)))] if v else float("nan")

def ventanas(path, w=10):
    d = json.load(open(path))
    r, vus = d["requests"], d["vus"]
    out, t = [], 0
    while t < d["duration_s"] - 1:
        rr = [x for x in r if t <= x[3] < t + w]
        vv = [v for tt, v in vus if t <= tt < t + w]
        if rr:
            ok = [x for x in rr if 200 <= x[1] < 300]
            out.append((t + w / 2, max(vv) if vv else 0, len(ok) / w,
                        pct([x[2] for x in rr], .95), 100 * (len(rr) - len(ok)) / len(rr)))
        t += w
    return out

def estilo(ax, titulo, ylabel):
    ax.set_title(titulo, loc="left", color=TXT, fontsize=11, fontweight="bold")
    ax.set_ylabel(ylabel, color=TXT2, fontsize=9)
    ax.grid(axis="y", color=GRID, linewidth=0.8)
    ax.set_axisbelow(True)
    for s in ("top", "right"):
        ax.spines[s].set_visible(False)
    for s in ("left", "bottom"):
        ax.spines[s].set_color("#bbbbbb")
    ax.tick_params(colors=TXT2, labelsize=8)

def grafica_estres():
    a, d = ventanas("stress_before.json"), ventanas("stress_after.json")
    fig, axs = plt.subplots(4, 1, figsize=(9, 11), sharex=True)
    specs = [(1, "Usuarios virtuales (VUs)", "VUs"),
             (2, "Throughput exitoso (ventanas de 10 s)", "req/s"),
             (3, "Latencia P95 (ventanas de 10 s)", "ms"),
             (4, "Tasa de error HTTP (incluye timeouts de 5 s)", "%")]
    for ax, (i, tit, yl) in zip(axs, specs):
        for serie, color, nombre in ((a, ANTES, "Antes"), (d, DESPUES, "Después")):
            xs, ys = [p[0] for p in serie], [p[i] for p in serie]
            ax.plot(xs, ys, color=color, linewidth=2, label=nombre)
            ax.annotate(nombre, (xs[-1], ys[-1]), xytext=(4, 0), textcoords="offset points",
                        color=TXT2, fontsize=8, va="center")
        estilo(ax, tit, yl)
        if i == 3:
            ax.axhline(500, color=TXT2, linewidth=1, linestyle="--")
            ax.text(2, 650, "umbral P95 = 500 ms", color=TXT2, fontsize=8, va="bottom")
    axs[0].legend(frameon=False, fontsize=9, loc="upper left")
    axs[-1].set_xlabel("segundos desde el inicio de la prueba", color=TXT2, fontsize=9)
    fig.suptitle("Prueba de estrés: antes y después de la optimización (SUT con 1 vCPU)",
                 x=0.01, ha="left", color=TXT, fontsize=12)
    fig.tight_layout()
    fig.savefig("grafica_estres_antes_despues.png", dpi=130, facecolor="white")

def grafica_carga():
    fig, ax = plt.subplots(figsize=(9, 3.6))
    for path, color, nombre in (("load_before.json", ANTES, "Antes"), ("load_after.json", DESPUES, "Después")):
        w = ventanas(path, 10)
        xs, ys = [p[0] for p in w], [p[3] for p in w]
        ax.plot(xs, ys, color=color, linewidth=2, label=nombre)
        ax.annotate(nombre, (xs[-1], ys[-1]), xytext=(4, 0), textcoords="offset points", color=TXT2, fontsize=8, va="center")
    ax.axhline(500, color=TXT2, linewidth=1, linestyle="--")
    ax.text(2, 470, "umbral P95 = 500 ms", color=TXT2, fontsize=8, va="top")
    estilo(ax, "Prueba de carga (15 VUs nominales): latencia P95 por ventana de 10 s", "ms")
    ax.set_xlabel("segundos desde el inicio de la prueba", color=TXT2, fontsize=9)
    ax.legend(frameon=False, fontsize=9, loc="upper right")
    fig.tight_layout()
    fig.savefig("grafica_carga_antes_despues.png", dpi=130, facecolor="white")

grafica_estres()
grafica_carga()
print("ok")
