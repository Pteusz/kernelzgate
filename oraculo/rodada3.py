"""Rodada 3: harness corrigido (ver esperado3.json) + candidato WL + individualizacao."""
import json, random
import rodada2 as r2
import harness as r1
from harness import rotulo, rel, h, G, N, NIVEIS

TAU = 0.8

def similaridade(a, b, m, nivel):
    (na, ea), (nb, eb) = a, b
    eb_set = {(x, rel(r, nivel), y) for x, r, y in eb}
    pe = sum((m.get(x), rel(r, nivel), m.get(y)) in eb_set for x, r, y in ea)
    if nivel >= 2:                                   # correcao 2
        return pe / max(len(ea), len(eb))
    pn = sum(v in m and rotulo(na[v], nivel) == rotulo(nb[m[v]], nivel) for v in na)
    return (pe + pn) / (max(len(ea), len(eb)) + max(len(na), len(nb)))

r2.similaridade = similaridade                       # a busca exaustiva otimiza a formula corrigida

def subir(cand, a, b):
    for n in NIVEIS:
        m = cand.propor(a, b, n)
        if not m: continue
        s = similaridade(a, b, m, n)
        if s >= TAU:
            return {"nivel": n, "folga": round((s - TAU) / (1 - TAU), 3), "mapeamento": m}
    return None

def perturbar(g, k, semente):                        # correcao 1
    r = random.Random(semente); nos, ars = g; ars = list(ars); ids = sorted(nos)
    removidas, originais = set(), list(ars)
    for _ in range(k):
        alvo = r.choice([e for e in originais if e not in removidas])   # so remove aresta original
        ars.remove(alvo); removidas.add(alvo)
        while True:
            x, y = r.sample(ids, 2); novo = (x, f"r{r.randrange(2)}", y)
            if novo not in ars and novo not in removidas:
                ars.append(novo); break
    return G(nos, ars)

# ---------------------------------------------------------------- candidato novo
class WLIndividualizacao:
    nome = "WL + individualizacao-refinamento"
    MAX_RODADAS = 8
    def _adj(self, g, nivel):
        adj = {v: [] for v in g[0]}
        for x, r, y in g[1]:
            adj[x].append(("o", rel(r, nivel), y)); adj[y].append(("i", rel(r, nivel), x))
        return adj
    def refinar(self, adj, cor):
        k = len(set(cor.values()))
        for _ in range(self.MAX_RODADAS):
            cor = {v: h(cor[v] + str(sorted((d, r, cor[u]) for d, r, u in adj[v]))) for v in adj}
            k2 = len(set(cor.values()))
            if k2 == k: break
            k = k2
        return cor
    # identidade canonica exata (busca de individualizacao-refinamento)
    def _cert(self, g, adj, cor):
        cor = self.refinar(adj, cor)
        celulas = {}
        for v, c in cor.items(): celulas.setdefault(c, []).append(v)
        if all(len(vs) == 1 for vs in celulas.values()):
            ordem = sorted(cor, key=lambda v: cor[v]); idx = {v: i for i, v in enumerate(ordem)}
            return str((tuple(rotulo(g[0][v], 0) for v in ordem),
                        tuple(sorted((idx[x], r, idx[y]) for x, r, y in g[1]))))
        alvo = min((vs for vs in celulas.values() if len(vs) > 1), key=lambda vs: (len(vs), cor[vs[0]]))
        return min(self._cert(g, adj, {**cor, v: h(cor[v] + "!")}) for v in alvo)
    def identidade(self, g):
        adj = self._adj(g, 0)
        return h(self._cert(g, adj, {v: h(rotulo(d, 0)) for v, d in g[0].items()}))
    # mapeamento: casa o que o refinamento separa; desempata individualizando
    def propor(self, a, b, nivel):
        adja, adjb = self._adj(a, nivel), self._adj(b, nivel)
        m = {}
        while len(m) < len(a[0]) and len(m) < len(b[0]):
            ca = {v: (f"ind{sorted(m).index(v)}" if v in m else h(rotulo(d, nivel))) for v, d in a[0].items()}
            ordem = sorted(m)
            cb = {w: h(rotulo(d, nivel)) for w, d in b[0].items()}
            for i, v in enumerate(ordem): cb[m[v]] = f"ind{i}"
            ca, cb = self.refinar(adja, ca), self.refinar(adjb, cb)
            ua = [v for v in sorted(a[0]) if v not in m]
            usados = set(m.values()); ub = [w for w in sorted(b[0]) if w not in usados]
            na, nb = {}, {}
            for v in ua: na.setdefault(ca[v], []).append(v)
            for w in ub: nb.setdefault(cb[w], []).append(w)
            unicos = [(vs[0], nb[c][0]) for c, vs in na.items() if len(vs) == 1 and len(nb.get(c, [])) == 1]
            if unicos:
                m.update(dict(unicos)); continue
            v = min(ua, key=lambda v: (len(na[ca[v]]), ca[v], v))
            cands = nb.get(ca[v]) or ub
            def consistencia(w):
                s = 0
                for d, r, x in adja[v]:
                    if x in m: s += (d, r, m[x]) in {(dd, rr, y) for dd, rr, y in adjb[w]}
                return s
            w = max(cands, key=lambda w: (consistencia(w), -cands.index(w)))
            m[v] = w
        return m

CANDIDATOS = [r2.WL(), r2.AU(), r2.VSA(), WLIndividualizacao()]

def rodar():
    base = r2.aleatorio(8, 10, 1)
    copia, _ = r2.renomear(base, "w", 2)
    tabela = []
    for c in CANDIDATOS:
        lin = {"candidato": c.nome}
        # C1
        r = subir(c, r1.g1, r1.g1b)
        lin["C1"] = c.identidade(r1.g1) == c.identidade(r1.g1b) and bool(r and r["nivel"] == 0)
        # C1b
        lin["C1b"] = c.identidade(r2.regular("k33")) != c.identidade(r2.regular("prisma"))
        # C2
        nova, _ = r2.renomear(base, "n", 3); antiga = r2.aleatorio(8, 10, 99)
        rn, ra = subir(c, base, nova), subir(c, base, antiga)
        lin["C2"] = rn is not None and (ra is None or (rn["nivel"], -rn["folga"]) < (ra["nivel"], -ra["folga"]))
        # C3
        def escolher(pecas):
            res = [(nm, subir(c, r1.encaixe, p)) for nm, p in pecas]
            res = [(nm, x) for nm, x in res if x is not None and x["nivel"] <= 2]
            if not res: return None
            nm, x = min(res, key=lambda t: (t[1]["nivel"], -t[1]["folga"])); return [nm, x["nivel"]]
        comA = escolher([("A", r1.pecaA), ("B", r1.pecaB), ("estranha", r1.estranha)])
        semA = escolher([("B", r1.pecaB), ("estranha", r1.estranha)])
        re_ = subir(c, r1.encaixe, r1.estranha)
        lin["C3"] = comA == ["A", 0] and semA == ["B", 2] and not (re_ and re_["nivel"] <= 2)
        lin["C3_det"] = {"com_A": comA, "sem_A": semA, "estranha": re_ and re_["nivel"]}
        # C4
        r4 = subir(c, base, r2.aleatorio(8, 10, 5))
        lin["C4"] = r4 is None
        lin["C4_det"] = r4 and {"nivel": r4["nivel"], "folga": r4["folga"]}
        # C5
        r5 = subir(c, r1.funilA, r1.funilB); r5b = subir(c, r1.apagar_rotulos(r1.funilA), r1.funilB)
        vaza = bool(r5) and any(v in json.dumps(r5) for v in r1.VALORES_A)
        lin["C5"] = bool(r5 and r5["nivel"] == 2 and r5["mapeamento"] == {"a1": "b1", "a2": "b2", "a3": "b3", "a4": "b4"}
                         and r5b and r5b["mapeamento"] == r5["mapeamento"] and not vaza)
        # C6
        circ = G({"f": N("Conica", "circulo"), "p1": N("Eixo", "r=1"), "p2": N("Eixo", "r=1")}, [("f", "eixo", "p1"), ("f", "eixo", "p2")])
        elip = G({"g": N("Conica", "elipse"), "q1": N("Eixo", "a=1"), "q2": N("Eixo", "b=2")}, [("g", "eixo", "q1"), ("g", "eixo", "q2")])
        r6 = subir(c, circ, elip)
        lin["C6"] = bool(r6 and r6["nivel"] == 1 and all(circ[0][v]["tipo"] == elip[0][w]["tipo"] for v, w in r6["mapeamento"].items()))
        # C7
        u = [r2.aleatorio(3, 2, 10 + i) for i in range(3)]
        def juntar(us, pre):
            nos, ars = {}, []
            for i, (nn, aa) in enumerate(us):
                nos.update({f"{pre}{i}{v}": d for v, d in nn.items()})
                ars += [(f"{pre}{i}{x}", rr, f"{pre}{i}{y}") for x, rr, y in aa]
            ars += [(f"{pre}0v0", "liga", f"{pre}1v0"), (f"{pre}1v0", "liga", f"{pre}2v0")]
            return G(nos, ars)
        r7 = subir(c, juntar(u, "x"), juntar(u, "y"))
        lin["C7"] = bool(r7 and r7["nivel"] == 0)
        # C8
        serie = []
        for k in range(5):
            x = subir(c, base, perturbar(copia, k, 7) if k else copia)
            serie.append(None if x is None else [x["nivel"], x["folga"]])
        f0 = [s[1] if s and s[0] == 0 else 0 for s in serie]
        lin["C8_serie"] = serie
        lin["C8"] = (serie[1] is not None and serie[1][0] == 0 and serie[2] is not None and serie[2][0] == 0
                     and serie[4] is None and all(f0[i] >= f0[i + 1] for i in range(4))
                     and all(s is None or s[0] == 0 for s in serie))
        # C9
        lin["C9"] = json.dumps(subir(c, base, copia)) == json.dumps(subir(c, base, copia))
        # custo
        g12 = r2.aleatorio(12, 16, 3); g12b, _ = r2.renomear(g12, "z", 4)
        _, ms12, ok12 = r2.com_tempo(lambda: subir(c, g12, g12b), 2)
        g5k = r2.aleatorio(5000, 7000, 8); g5kb, _ = r2.renomear(g5k, "z", 9)
        r5k, ms5k, ok5k = r2.com_tempo(lambda: subir(c, g5k, g5kb), 10)
        lin["custo_n12_ms"] = None if ms12 is None else round(ms12, 1)
        lin["custo_n5000_ms"] = None if ms5k is None else round(ms5k)
        lin["custo"] = ok12 and ok5k and isinstance(r5k, dict)
        tabela.append(lin)
    return tabela

if __name__ == "__main__":
    t = rodar()
    json.dump(t, open("/home/claude/primitivo/resultado_rodada3.json", "w"), indent=2, ensure_ascii=False)
    for l in t: print(json.dumps(l, ensure_ascii=False))
