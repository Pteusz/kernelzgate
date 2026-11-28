"""Rodada 2: casos dificeis. Cada candidato so PROPOE um mapeamento por nivel;
a folga e o 'fecha' sao calculados pelo harness, iguais para todos."""
import itertools, json, random, time, signal
import numpy as np
from harness import rotulo, rel, h, G, N, NIVEIS

TAU = 0.8

def similaridade(a, b, m, nivel):
    (na, ea), (nb, eb) = a, b
    eb_set = {(x, rel(r, nivel), y) for x, r, y in eb}
    pe = sum((m.get(x), rel(r, nivel), m.get(y)) in eb_set for x, r, y in ea)
    pn = sum(v in m and rotulo(na[v], nivel) == rotulo(nb[m[v]], nivel) for v in na)
    return (pe + pn) / (max(len(ea), len(eb)) + max(len(na), len(nb)))

def subir(cand, a, b):
    for n in NIVEIS:
        m = cand.propor(a, b, n)
        if m is None: continue
        s = similaridade(a, b, m, n)
        if s >= TAU:
            return {"nivel": n, "folga": round((s - TAU) / (1 - TAU), 3), "mapeamento": m}
    return None

# ---------------------------------------------------------------- candidatos
class WL:
    nome = "WL + hash-consing"
    def hist(self, g, nivel, iters=3):
        nos, ars = g
        cor = {v: h(rotulo(d, nivel)) for v, d in nos.items()}
        out = [cor]
        for _ in range(iters):
            viz = {v: [] for v in nos}
            for x, r, y in ars:
                viz[x].append(("o", rel(r, nivel), cor[y])); viz[y].append(("i", rel(r, nivel), cor[x]))
            cor = {v: h(cor[v] + str(sorted(viz[v]))) for v in nos}
            out.append(cor)
        return out
    def identidade(self, g): return h(str(sorted(self.hist(g, 0)[-1].values())))
    def propor(self, a, b, nivel):
        ha, hb = self.hist(a, nivel), self.hist(b, nivel)
        m, livres = {}, set(b[0])
        for t in range(len(ha) - 1, -1, -1):           # do padrao mais fundo ao mais raso
            grupos = {}
            for w in sorted(livres): grupos.setdefault(hb[t][w], []).append(w)
            for v in sorted(a[0]):
                if v in m: continue
                cand = grupos.get(ha[t][v])
                if cand:
                    w = cand.pop(0); m[v] = w; livres.discard(w)
        return m

class AU:
    nome = "Anti-unificacao (busca exaustiva)"
    LIMITE_NOS = 10
    def identidade(self, g):
        nos, ars = g
        if len(nos) > self.LIMITE_NOS: raise TimeoutError
        melhor = None
        for perm in itertools.permutations(sorted(nos)):
            idx = {v: i for i, v in enumerate(perm)}
            s = str((tuple(rotulo(nos[v], 0) for v in perm), tuple(sorted((idx[x], r, idx[y]) for x, r, y in ars))))
            melhor = s if melhor is None or s < melhor else melhor
        return h(melhor)
    def propor(self, a, b, nivel):
        if max(len(a[0]), len(b[0])) > self.LIMITE_NOS: raise TimeoutError
        va, vb = sorted(a[0]), sorted(b[0])
        if len(va) > len(vb): return None
        melhor, ms = None, -1
        for perm in itertools.permutations(vb, len(va)):
            m = dict(zip(va, perm)); s = similaridade(a, b, m, nivel)
            if s > ms: melhor, ms = m, s
        return melhor

class VSA:
    nome = "Heap/torsor em vetores simbolicos"
    D = 4096
    def vec(self, s):
        return np.random.default_rng(int(h(s), 16) % 2**32).choice(np.array([-1, 1], np.int8), self.D)
    def ctx(self, g, nivel, iters=3):
        nos, ars = g
        x = {v: self.vec("n:" + rotulo(d, nivel)).astype(np.int32) for v, d in nos.items()}
        rv = {}
        for _ in range(iters):
            novo = {v: x[v].copy() for v in nos}
            for p, r, q in ars:
                ko, ki = ("o:" + rel(r, nivel)), ("i:" + rel(r, nivel))
                if ko not in rv: rv[ko], rv[ki] = self.vec(ko), self.vec(ki)
                novo[p] += rv[ko] * x[q]; novo[q] += rv[ki] * x[p]
            x = {v: np.where(novo[v] >= 0, 1, -1).astype(np.int32) for v in nos}
        return x
    def identidade(self, g):
        s = sum(self.ctx(g, 0).values()); return h(str(np.sign(s).tolist()))
    def propor(self, a, b, nivel):
        xa, xb = self.ctx(a, nivel), self.ctx(b, nivel)
        va, vb = sorted(xa), sorted(xb)
        A = np.stack([xa[v] for v in va]).astype(np.float32); B = np.stack([xb[w] for w in vb]).astype(np.float32)
        S = A @ B.T
        m, usados = {}, set()
        for idx in np.dstack(np.unravel_index(np.argsort(-S, axis=None), S.shape))[0]:
            i, j = int(idx[0]), int(idx[1])
            if va[i] in m or j in usados: continue
            m[va[i]] = vb[j]; usados.add(j)
            if len(m) == len(va): break
        return m

CANDIDATOS = [WL(), AU(), VSA()]

# ---------------------------------------------------------------- fixtures
def aleatorio(n, e, semente, tipos=3, rels=2):
    r = random.Random(semente)
    nos = {f"v{i}": N(f"T{r.randrange(tipos)}", f"val{semente}_{i}") for i in range(n)}
    ars = set()
    while len(ars) < e:
        x, y = r.sample(range(n), 2); ars.add((f"v{x}", f"r{r.randrange(rels)}", f"v{y}"))
    return G(nos, sorted(ars))

def renomear(g, prefixo, semente):
    r = random.Random(semente); ids = list(g[0]); novos = ids[:]; r.shuffle(novos)
    t = {v: f"{prefixo}{i}" for i, v in enumerate(novos)}
    return G({t[v]: dict(d) for v, d in g[0].items()}, [(t[x], rr, t[y]) for x, rr, y in g[1]]), t

def perturbar(g, k, semente):
    r = random.Random(semente); nos, ars = g; ars = list(ars); ids = sorted(nos)
    for _ in range(k):
        ars.pop(r.randrange(len(ars)))
        while True:
            x, y = r.sample(ids, 2); novo = (x, f"r{r.randrange(2)}", y)
            if novo not in ars: ars.append(novo); break
    return G(nos, ars)

def regular(tipo):
    nos = {f"u{i}": N("T", "x") for i in range(6)}
    if tipo == "k33": pares = [(i, j) for i in range(3) for j in range(3, 6)]
    else: pares = [(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3), (0, 3), (1, 4), (2, 5)]
    ars = []
    for i, j in pares: ars += [(f"u{i}", "r", f"u{j}"), (f"u{j}", "r", f"u{i}")]
    return G(nos, ars)

def com_tempo(f, limite):
    t0 = time.perf_counter()
    try:
        r = f(); ms = (time.perf_counter() - t0) * 1000
        return r, ms, ms <= limite * 1000
    except TimeoutError:
        return "estourou", None, False

def rodar():
    base = aleatorio(8, 10, 1)
    copia, trad = renomear(base, "w", 2)
    tabela = []
    for c in CANDIDATOS:
        lin = {"candidato": c.nome}
        # C1b: regulares nao isomorfos
        lin["C1b_regulares"] = c.identidade(regular("k33")) != c.identidade(regular("prisma"))
        # C2: peca nova compativel x antiga incompativel (saliencia so pela forma)
        nova, _ = renomear(base, "n", 3); antiga = aleatorio(8, 10, 99)
        rn, ra = subir(c, base, nova), subir(c, base, antiga)
        lin["C2"] = rn is not None and (ra is None or (rn["nivel"], -rn["folga"]) < (ra["nivel"], -ra["folga"]))
        # C4: nada compativel
        lin["C4_nao_fecha"] = subir(c, base, aleatorio(8, 10, 5)) is None
        # C6: familia por parametro (circulo x elipse)
        circ = G({"f": N("Conica", "circulo"), "p1": N("Eixo", "r=1"), "p2": N("Eixo", "r=1")},
                 [("f", "eixo", "p1"), ("f", "eixo", "p2")])
        elip = G({"g": N("Conica", "elipse"), "q1": N("Eixo", "a=1"), "q2": N("Eixo", "b=2")},
                 [("g", "eixo", "q1"), ("g", "eixo", "q2")])
        r6 = subir(c, circ, elip)
        delta = r6 and [(circ[0][v]["valor"], elip[0][w]["valor"]) for v, w in r6["mapeamento"].items()
                        if circ[0][v]["valor"] != elip[0][w]["valor"]]
        lin["C6"] = bool(r6 and r6["nivel"] == 1 and delta and all(circ[0][v]["tipo"] == elip[0][w]["tipo"] for v, w in r6["mapeamento"].items()))
        # C7: arranjo de 3 unidades
        u = [aleatorio(3, 2, 10 + i) for i in range(3)]
        def juntar(us, pre):
            nos, ars = {}, []
            for i, (nn, aa) in enumerate(us):
                nos.update({f"{pre}{i}{v}": d for v, d in nn.items()})
                ars += [(f"{pre}{i}{x}", r, f"{pre}{i}{y}") for x, r, y in aa]
            ars += [(f"{pre}0v0", "liga", f"{pre}1v0"), (f"{pre}1v0", "liga", f"{pre}2v0")]
            return G(nos, ars)
        r7 = subir(c, juntar(u, "x"), juntar(u, "y"))
        lin["C7"] = bool(r7 and r7["nivel"] == 0)
        # C8: folga graduada sob perturbacao
        folgas = []
        for k in range(5):
            r = subir(c, base, perturbar(copia, k, 7)) if k else subir(c, base, copia)
            folgas.append(None if r is None else (r["nivel"], r["folga"]))
        f0 = [f[1] if f and f[0] == 0 else 0 for f in folgas]
        lin["C8_folgas_nivel0"] = f0
        lin["C8"] = (folgas[1] is not None and folgas[1][0] == 0 and 0 < folgas[1][1] < 1 and
                     folgas[2] is not None and folgas[4] is None or (folgas[4] and folgas[4][0] > 0)) and \
                    all(f0[i] >= f0[i + 1] for i in range(4))
        # C9: determinismo
        lin["C9"] = json.dumps(subir(c, base, copia)) == json.dumps(subir(c, base, copia))
        # custo
        g12 = aleatorio(12, 16, 3); g12b, _ = renomear(g12, "z", 4)
        _, ms12, ok12 = com_tempo(lambda: subir(c, g12, g12b), 2)
        g5k = aleatorio(5000, 7000, 8); g5kb, _ = renomear(g5k, "z", 9)
        r5k, ms5k, ok5k = com_tempo(lambda: subir(c, g5k, g5kb), 10)
        lin["custo_n12_ms"] = None if ms12 is None else round(ms12, 1)
        lin["custo_n5000_ms"] = None if ms5k is None else round(ms5k)
        lin["custo_ok"] = ok12 and ok5k
        lin["n5000_fecha"] = isinstance(r5k, dict)
        tabela.append(lin)
    return tabela

if __name__ == "__main__":
    t = rodar()
    json.dump(t, open("/home/claude/primitivo/resultado_rodada2.json", "w"), indent=2, ensure_ascii=False)
    for l in t: print(json.dumps(l, ensure_ascii=False))
