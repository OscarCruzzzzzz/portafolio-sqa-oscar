import json, sys, statistics as stt
def load(p): return json.load(open(p))
def pct(v, q):
    v = sorted(v); return v[min(len(v)-1, int(q*len(v)))] if v else float('nan')
def summary(p):
    d = load(p); r = d["requests"]; dur = d["duration_s"]
    ok = [x for x in r if 200 <= x[1] < 300]; lat = [x[2] for x in r]
    return dict(n=len(r), ok=len(ok), err=100*(len(r)-len(ok))/len(r), thr_total=len(r)/dur, thr_ok=len(ok)/dur,
                p50=pct(lat,.5), p90=pct(lat,.9), p95=pct(lat,.95), p99=pct(lat,.99), max=max(lat), mean=stt.mean(lat), dur=dur,
                p95_get=pct([x[2] for x in r if x[0]=="get"],.95), p95_post=pct([x[2] for x in r if x[0]=="post"],.95))
def windows(p, w=10):
    d = load(p); r = d["requests"]; vus = d["vus"]; out = []
    t = 0
    while t < d["duration_s"]:
        rr = [x for x in r if t <= x[3] < t+w]
        vv = [v for (tt, v) in vus if t <= tt < t+w]
        if rr:
            ok = [x for x in rr if 200 <= x[1] < 300]
            out.append(dict(t=t, vus=max(vv) if vv else 0, thr=len(ok)/w, p95=pct([x[2] for x in rr],.95), err=100*(len(rr)-len(ok))/len(rr)))
        t += w
    return out
if __name__ == "__main__":
    for f in sys.argv[1:]:
        s = summary(f); print(f, {k: round(v, 2) for k, v in s.items()})
        if "stress" in f:
            for w in windows(f, 10): print("   t=%3d vus=%3d thr=%5.1f p95=%7.1f err=%5.1f" % (w["t"], w["vus"], w["thr"], w["p95"], w["err"]))
