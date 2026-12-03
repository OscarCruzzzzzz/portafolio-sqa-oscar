"""CPU y memoria del SUT (docker stats, 1 muestra/≈2 s) contra VUs programados
de stress_test.js. Antes vs. después. uso: python3 graficar_cpu.py"""
import csv, json
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

ANTES, DESPUES = "#f47230", "#257de0"
TXT, TXT2, GRID = "#191919", "#666666", "#e6e6e6"
STAGES = [(30, 20), (30, 40), (30, 60), (30, 80), (30, 100), (30, 150), (30, 150), (20, 0)]

def vus_at(t):
    prev, acc = 0, 0
    for d, tgt in STAGES:
        if t <= acc + d:
            return prev + (tgt - prev) * (t - acc) / d
        acc += d; prev = tgt
    return 0

def serie(tag):
    r = list(csv.DictReader(open(f"cpu_{tag}.csv")))
    t0 = int(r[0]["epoch_s"])
    return [int(x["epoch_s"]) - t0 for x in r], [float(x["cpu_pct"]) for x in r], [float(x["mem_mb"]) for x in r]

def estilo(ax, titulo, ylabel):
    ax.set_title(titulo, loc="left", color=TXT, fontsize=11, fontweight="bold")
    ax.set_ylabel(ylabel, color=TXT2, fontsize=9)
    ax.grid(axis="y", color=GRID, linewidth=0.8); ax.set_axisbelow(True)
    for s in ("top", "right"): ax.spines[s].set_visible(False)
    for s in ("left", "bottom"): ax.spines[s].set_color("#bbbbbb")
    ax.tick_params(colors=TXT2, labelsize=8)

fig, axs = plt.subplots(3, 1, figsize=(9, 9), sharex=True)
xs = list(range(0, 231))
axs[0].plot(xs, [vus_at(x) for x in xs], color=TXT2, linewidth=2)
estilo(axs[0], "Usuarios virtuales programados (stress_test.js)", "VUs")
for tag, color, nombre in (("antes", ANTES, "Antes"), ("despues", DESPUES, "Después")):
    t, c, m = serie(tag)
    k = json.load(open(f"k6_stress_{tag}_cpu.json"))["metrics"]
    rps = k["http_reqs"]["rate"]
    lab = f"{nombre} ({rps:.1f} req/s)"
    axs[1].plot(t, c, color=color, linewidth=2, label=lab)
    axs[2].plot(t, m, color=color, linewidth=2, label=nombre)
    axs[2].annotate(nombre, (t[-1], m[-1]), xytext=(4, 0), textcoords="offset points", color=TXT2, fontsize=8, va="center")
axs[1].axhline(100, color=TXT2, linewidth=1, linestyle="--")
axs[1].text(2, 103, "límite: 1 vCPU = 100 %", color=TXT2, fontsize=8, va="bottom")
estilo(axs[1], "CPU del SUT (docker stats)", "% de 1 vCPU")
axs[1].legend(frameon=False, fontsize=9, loc="lower center")
estilo(axs[2], "Memoria del SUT (docker stats)", "MB")
axs[2].legend(frameon=False, fontsize=9, loc="upper left")
axs[-1].set_xlabel("segundos desde el inicio de la prueba de estrés", color=TXT2, fontsize=9)
fig.suptitle("Correlación tráfico ↔ recursos: estrés antes y después (k6 en la Mac, SUT con 1 vCPU)", x=0.01, ha="left", color=TXT, fontsize=12)
fig.tight_layout()
fig.savefig("grafica_cpu_antes_despues.png", dpi=130, facecolor="white")
print("ok")
