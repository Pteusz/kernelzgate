"""Rodada 1 do encaixe 'primitivo': casos C1, C3, C5 x 3 candidatos.

Representacao comum: grafo rotulado dirigido.
  nos:     {id: {"tipo": str, "valor": str|None}}
  arestas: [(origem, relacao, destino)]
Niveis de abstracao (a escada e do harness, igual para todos):
  L0 tipo+valor+relacao | L1 tipo+relacao | L2 so relacao | L3 so a forma
"""
import hashlib, itertools, json, random, time
import numpy as np

NIVEIS = [0, 1, 2, 3]

def rotulo(no, nivel):
    if nivel == 0: return f"{no['tipo']}={no['valor']}"
    if nivel == 1: return no["tipo"]
    return "*"

def rel(r, nivel):
    return r if nivel <= 2 else "*"

def h(s):
    return hashlib.sha256(s.encode()).hexdigest()[:16]

# ---------------------------------------------------------------- candidatos
class WLHash:
    nome = "WL + hash-consing"
    def __init__(self, iters=3): self.iters = iters
    def cores(self, g, nivel):
        nos, ars = g
        cor = {v: h(rotulo(d, nivel)) for v, d in nos.items()}
        for _ in range(self.iters):
            viz = {v: [] for v in nos}
            for a, r, b in ars:
                viz[a].append(("out", rel(r, nivel), cor[b]))
                viz[b].append(("in", rel(r, nivel), cor[a]))
            cor = {v: h(cor[v] + str(sorted(viz[v]))) for v in nos}
        return cor
    def identidade(self, g):
        return h(str(sorted(self.cores(g, 0).values())))
    def corresponder(self, a, b, nivel):
        ca, cb = self.cores(a, nivel), self.cores(b, nivel)
        if sorted(ca.values()) != sorted(cb.values()):
            return None
        inv = {}
        for v, c in cb.items(): inv.setdefault(c, []).append(v)
        mapa = {v: inv[c][0] for v, c in ca.items() if len(inv[c]) == 1}
        return {"mapeamento": mapa, "folga": len(mapa) / len(ca)}

class AntiUnificacao:
    nome = "Anti-unificacao (isomorfismo + LGG)"
    def _iso(self, a, b, nivel):
        (na, ea), (nb, eb) = a, b
        if len(na) != len(nb) or len(ea) != len(eb): return None
        va, vb = sorted(na), sorted(nb)
        eb_set = {(x, rel(r, nivel), y) for x, r, y in eb}
        for perm in itertools.permutations(vb):
            m = dict(zip(va, perm))
            if any(rotulo(na[v], nivel) != rotulo(nb[m[v]], nivel) for v in va):
                continue
            if all((m[x], rel(r, nivel), m[y]) in eb_set for x, r, y in ea):
                return m
        return None
    def identidade(self, g):
        nos, ars = g
        melhor = None
        for perm in itertools.permutations(sorted(nos)):
            idx = {v: i for i, v in enumerate(perm)}
            forma = (tuple(rotulo(nos[v], 0) for v in perm),
                     tuple(sorted((idx[x], r, idx[y]) for x, r, y in ars)))
            s = str(forma)
            if melhor is None or s < melhor: melhor = s
        return h(melhor)
    def corresponder(self, a, b, nivel):
        m = self._iso(a, b, nivel)
        if m is None: return None
        variaveis = sum(rotulo(a[0][v], 0) != rotulo(b[0][m[v]], 0) for v in m)
        return {"mapeamento": m, "folga": 1 - variaveis / len(m)}

class VetorSimbolico:
    nome = "Heap/torsor em vetores simbolicos"
    D, LIMIAR = 4096, 0.9
    def vec(self, s):
        rng = np.random.default_rng(int(h(s), 16) % (2**32))
        return rng.choice([-1.0, 1.0], self.D)
    def ctx(self, g, nivel, iters=3):
        nos, ars = g
        x = {v: self.vec("no:" + rotulo(d, nivel)) for v, d in nos.items()}
        for _ in range(iters):
            novo = {v: x[v].copy() for v in nos}
            for a, r, b in ars:
                novo[a] += self.vec("out:" + rel(r, nivel)) * x[b]   # binding
                novo[b] += self.vec("in:" + rel(r, nivel)) * x[a]
            x = {v: np.sign(novo[v] + 1e-9) for v in nos}
        return x
    @staticmethod
    def cos(u, v): return float(u @ v / (np.linalg.norm(u) * np.linalg.norm(v)))
    def identidade(self, g):
        s = sum(self.ctx(g, 0).values())
        return h(str(np.sign(s).astype(int).tolist()))
    def corresponder(self, a, b, nivel):
        xa, xb = self.ctx(a, nivel), self.ctx(b, nivel)
        c = self.cos(sum(xa.values()), sum(xb.values()))
        if c < self.LIMIAR: return None
        mapa = {v: max(xb, key=lambda w: self.cos(xa[v], xb[w])) for v in xa}
        return {"mapeamento": mapa, "folga": (c - self.LIMIAR) / (1 - self.LIMIAR)}

CANDIDATOS = [WLHash(), AntiUnificacao(), VetorSimbolico()]

def subir(cand, a, b):
    """Regra de ocupacao: tenta do nivel mais concreto e sobe so com quebra."""
    for n in NIVEIS:
        r = cand.corresponder(a, b, n)
        if r is not None:
            return {"nivel": n, **r}
    return None

# ---------------------------------------------------------------- fixtures
def G(nos, ars): return (nos, ars)
def N(t, v=None): return {"tipo": t, "valor": v}

# C1: mesma estrutura, ids e ordem de insercao diferentes
g1 = G({"x": N("Lista", "l"), "y": N("Funcao", "f"), "z": N("Numero", "n")},
       [("x", "recebe", "y"), ("y", "devolve", "z")])
g1b = G({"q": N("Numero", "n"), "p": N("Funcao", "f"), "o": N("Lista", "l")},
        [("p", "devolve", "q"), ("o", "recebe", "p")])

# C3: encaixe e tres pecas
encaixe = G({"e1": N("Lista", "?"), "e2": N("Funcao", "?"), "e3": N("Numero", "?")},
            [("e1", "recebe", "e2"), ("e2", "devolve", "e3")])
pecaA = G({"a1": N("Lista", "?"), "a2": N("Funcao", "?"), "a3": N("Numero", "?")},
          [("a1", "recebe", "a2"), ("a2", "devolve", "a3")])
pecaB = G({"b1": N("Registro", "?"), "b2": N("Rotina", "?"), "b3": N("Numero", "?")},
          [("b1", "recebe", "b2"), ("b2", "devolve", "b3")])
estranha = G({"s1": N("Lista", "?"), "s2": N("Funcao", "?"), "s3": N("Numero", "?")},
             [("s1", "recebe", "s2"), ("s2", "devolve", "s3"), ("s3", "devolve", "s1")])

# C5: dois funis de dominios diferentes, mesma estrutura de relacoes
funilA = G({"a1": N("Anuncio", "Campanha Lagoa R$30"), "a2": N("Conversa", "lead 21 99999-0000"),
            "a3": N("Visita", "Apto 302 Botafogo"), "a4": N("Criativo", "foto_fachada.jpg")},
           [("a1", "leva_a", "a2"), ("a2", "leva_a", "a3"), ("a1", "tem", "a4")])
funilB = G({"b1": N("Post", "post 12/11"), "b2": N("Comentario", "c88"),
            "b3": N("Seguidor", "s9"), "b4": N("Imagem", "img.png")},
           [("b1", "leva_a", "b2"), ("b2", "leva_a", "b3"), ("b1", "tem", "b4")])
VALORES_A = [d["valor"] for d in funilA[0].values()]

def apagar_rotulos(g, semente=7):
    rnd = random.Random(semente)
    nos = {v: N("T" + str(rnd.randint(0, 10**6)), None) for v in g[0]}
    return G(nos, list(g[1]))

# ---------------------------------------------------------------- rodada 1
def rodar():
    esperado = json.load(open("/home/claude/primitivo/esperado.json"))
    linhas = []
    for c in CANDIDATOS:
        t0 = time.perf_counter()
        # C1
        r1 = subir(c, g1, g1b)
        c1 = (c.identidade(g1) == c.identidade(g1b)) and r1 is not None and r1["nivel"] == 0
        # C3
        def escolher(pecas):
            res = [(nome, subir(c, encaixe, p)) for nome, p in pecas]
            res = [(n, r) for n, r in res if r is not None and r["nivel"] <= 2]
            if not res: return None, None
            n, r = min(res, key=lambda t: (t[1]["nivel"], -t[1]["folga"]))
            return n, r["nivel"]
        comA = escolher([("A", pecaA), ("B", pecaB), ("estranha", estranha)])
        semA = escolher([("B", pecaB), ("estranha", estranha)])
        r_estr = subir(c, encaixe, estranha)
        estr_fecha = r_estr is not None and r_estr["nivel"] <= 2
        e3 = esperado["C3"]
        c3 = (comA == (e3["com_A"]["escolhido"], e3["com_A"]["nivel"]) and
              semA == (e3["sem_A"]["escolhido"], e3["sem_A"]["nivel"]) and
              estr_fecha == e3["estranha_fecha_ate_L2"])
        # C5
        r5 = subir(c, funilA, funilB)
        r5b = subir(c, apagar_rotulos(funilA), funilB)
        e5 = esperado["C5"]
        vaza = r5 is not None and any(v in json.dumps(r5) for v in VALORES_A)
        c5 = (r5 is not None and r5["nivel"] == e5["nivel"] and r5["mapeamento"] == e5["mapeamento"]
              and r5b is not None and r5b["mapeamento"] == r5["mapeamento"]
              and r5b["nivel"] == r5["nivel"] and not vaza)
        ms = (time.perf_counter() - t0) * 1000
        linhas.append({"candidato": c.nome, "C1": c1, "C3": c3, "C5": c5,
                       "C3_detalhe": {"com_A": comA, "sem_A": semA, "estranha_ate_L2": estr_fecha},
                       "C5_detalhe": {"nivel": r5 and r5["nivel"], "folga": r5 and round(r5["folga"], 2),
                                      "mapeamento": r5 and r5["mapeamento"],
                                      "sem_rotulos_igual": bool(r5b and r5 and r5b["mapeamento"] == r5["mapeamento"]),
                                      "vaza": vaza},
                       "ms": round(ms, 1)})
    return linhas

if __name__ == "__main__":
    res = rodar()
    json.dump(res, open("/home/claude/primitivo/resultado_rodada1.json", "w"), indent=2, ensure_ascii=False)
    for l in res:
        print(json.dumps(l, ensure_ascii=False))
