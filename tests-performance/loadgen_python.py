"""Réplica en Python del perfil de k6 (mismas etapas, think time, mezcla 90/10 y
timeout de 5 s). Se usó para las mediciones del reporte en un entorno sin Docker.

Generador de carga de modelo cerrado (réplica en Python de los scripts k6).
uso: loadgen.py BASE STAGES THINK POST_RATIO OUT.json
STAGES = "30s:20,120s:20,15s:0"  (rampa lineal de VUs, igual que k6 stages)"""
import asyncio, aiohttp, json, os, random, sys, time
BASE, STAGES, THINK, PR, OUT = sys.argv[1], sys.argv[2], float(sys.argv[3]), float(sys.argv[4]), sys.argv[5]
TIMEOUT = 5.0
H = {"Authorization": "Bearer " + os.environ.get("TOKEN", "sqa-token")}
tmpl = json.load(open(os.environ.get("TRAMA_STUDENTS", "../../src/mock/students.json")))["students"]
stages = [(float(d.rstrip("s")), int(t)) for d, t in (s.split(":") for s in STAGES.split(","))]
total = sum(d for d, _ in stages)
res, vus_tl = [], []
def target_at(t):
    prev, acc = 0, 0.0
    for d, tgt in stages:
        if t <= acc + d:
            return prev + (tgt - prev) * (t - acc) / d
        acc += d; prev = tgt
    return prev
async def one(sess):
    t0 = time.perf_counter()
    try:
        if random.random() < PR:
            s = dict(random.choice(tmpl)); s["id"] = random.randint(2000, 9000)
            async with sess.post(BASE + "/api/v1/students", json=s, headers=H) as r:
                await r.read(); st, k = r.status, "post"
        else:
            async with sess.get(f"{BASE}/api/v1/matches/{random.randint(1,1000)}?limit=10", headers=H) as r:
                await r.read(); st, k = r.status, "get"
    except Exception:
        st, k = 0, "timeout"
    return k, st, (time.perf_counter() - t0) * 1000
async def vu(sess, idx, start, stop_flags):
    while not stop_flags[idx] and time.perf_counter() - start < total:
        k, st, ms = await one(sess)
        res.append((k, st, ms, time.perf_counter() - start))
        await asyncio.sleep(THINK)
async def main():
    start = time.perf_counter()
    conn = aiohttp.TCPConnector(limit=0)
    async with aiohttp.ClientSession(connector=conn, timeout=aiohttp.ClientTimeout(total=TIMEOUT)) as sess:
        tasks, flags = [], []
        while (t := time.perf_counter() - start) < total:
            want = round(target_at(t))
            active = sum(1 for f in flags if not f)
            while active < want:
                flags.append(False); tasks.append(asyncio.create_task(vu(sess, len(flags) - 1, start, flags))); active += 1
            for i in range(len(flags) - 1, -1, -1):
                if active <= want: break
                if not flags[i]: flags[i] = True; active -= 1
            vus_tl.append((t, active))
            await asyncio.sleep(0.5)
        for i in range(len(flags)): flags[i] = True
        await asyncio.gather(*tasks)
    dur = time.perf_counter() - start
    json.dump({"stages": STAGES, "think": THINK, "post_ratio": PR, "duration_s": dur, "requests": res, "vus": vus_tl}, open(OUT, "w"))
    lat = sorted(r[2] for r in res); ok = [r for r in res if 200 <= r[1] < 300]
    p = lambda q: lat[min(len(lat) - 1, int(q * len(lat)))]
    print(f"n={len(res)} ok={len(ok)} err%={100*(len(res)-len(ok))/len(res):.2f} thr_ok={len(ok)/dur:.1f}/s "
          f"p50={p(.5):.1f} p90={p(.9):.1f} p95={p(.95):.1f} p99={p(.99):.1f} max={lat[-1]:.1f} ms  dur={dur:.0f}s")
asyncio.run(main())
