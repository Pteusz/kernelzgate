"""Roda o oraculo (candidato "dois modos + Merkle", rodada6.py) e exporta grafos
e resultados em JSON, para o teste em Rust comparar caso a caso.

uso: python3 oraculo_exportar.py <pasta-oraculo> [grafos.json]

Sem arquivo de grafos, exporta os casos do oraculo. Com ele ({"pares": [...]}),
calcula os mesmos resultados para os grafos dados."""
import json, random, sys, types

sys.modules["numpy"] = types.ModuleType("numpy")  # so o candidato VSA usa numpy
sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1])

import harness as r1, rodada2 as r2, rodada3 as r3, rodada6 as r6  # noqa: E402
from harness import G, N, NIVEIS  # noqa: E402

c = r6.Combo2()


def grafo(g):
    return {"nos": g[0], "arestas": [list(a) for a in g[1]]}


def de_json(d):
    return G(d["nos"], [tuple(a) for a in d["arestas"]])


def subir(a, b, tau):
    for n in NIVEIS:
        m = c.propor(a, b, n)
        if not m:
            continue
        s = r3.similaridade(a, b, m, n)
        if s >= tau:
            return {"nivel": n, "folga": 1.0 if tau == 1 else round((s - tau) / (1 - tau), 3)}
    return None


def par(nome, a, b):
    niveis = []
    for n in NIVEIS:
        m = c.propor(a, b, n)
        niveis.append({"mapa": m, "similaridade": r3.similaridade(a, b, m, n) if m else None})
    return {"nome": nome, "a": grafo(a), "b": grafo(b), "niveis": niveis,
            "tau08": subir(a, b, 0.8), "tau10": subir(a, b, 1.0)}


def casos():
    base = r2.aleatorio(8, 10, 1)
    copia, _ = r2.renomear(base, "w", 2)
    circ = G({"f": N("Conica", "circulo"), "p1": N("Eixo", "r=1"), "p2": N("Eixo", "r=1")},
             [("f", "eixo", "p1"), ("f", "eixo", "p2")])
    elip = G({"g": N("Conica", "elipse"), "q1": N("Eixo", "a=1"), "q2": N("Eixo", "b=2")},
             [("g", "eixo", "q1"), ("g", "eixo", "q2")])
    u = [r2.aleatorio(3, 2, 10 + i) for i in range(3)]

    def juntar(us, pre):
        nos, ars = {}, []
        for i, (nn, aa) in enumerate(us):
            nos.update({f"{pre}{i}{v}": d for v, d in nn.items()})
            ars += [(f"{pre}{i}{x}", rr, f"{pre}{i}{y}") for x, rr, y in aa]
        ars += [(f"{pre}0v0", "liga", f"{pre}1v0"), (f"{pre}1v0", "liga", f"{pre}2v0")]
        return G(nos, ars)

    pares = [
        par("C1", r1.g1, r1.g1b),
        par("C2_nova", base, r2.renomear(base, "n", 3)[0]),
        par("C2_antiga", base, r2.aleatorio(8, 10, 99)),
        par("C3_A", r1.encaixe, r1.pecaA),
        par("C3_B", r1.encaixe, r1.pecaB),
        par("C3_estranha", r1.encaixe, r1.estranha),
        par("C4", base, r2.aleatorio(8, 10, 5)),
        par("C5", r1.funilA, r1.funilB),
        par("C5_sem_rotulos", r1.apagar_rotulos(r1.funilA), r1.funilB),
        par("C6", circ, elip),
        par("C7", juntar(u, "x"), juntar(u, "y")),
        par("C8_k0", base, copia),
    ]
    pares += [par(f"C8_k{k}", base, r3.perturbar(copia, k, 7)) for k in range(1, 5)]
    g12 = r2.aleatorio(12, 16, 3)
    pares.append(par("custo_12", g12, r2.renomear(g12, "z", 4)[0]))
    g5k = r2.aleatorio(5000, 7000, 8)
    pares.append(par("custo_5000", g5k, r2.renomear(g5k, "z", 9)[0]))
    # Extras (alem dos casos do oraculo): grafos com ciclos, perturbados.
    for s in range(60):
        r = random.Random(1000 + s)
        n = r.randrange(2, 30)
        e = r.randrange(1, min(2 * n, n * (n - 1)) + 1)
        g = r2.aleatorio(n, e, 2000 + s, tipos=r.randrange(1, 4), rels=r.randrange(1, 3))
        if s % 2:  # valores repetidos criam empates
            g = G({v: N(d["tipo"], None) for v, d in g[0].items()}, g[1])
        outro = r2.renomear(g, "q", s)[0]
        k = r.randrange(0, 3)
        if k and 0 < len(g[1]) < n * (n - 1):
            outro = r3.perturbar(outro, min(k, len(g[1])), s)
        pares.append(par(f"extra_{s}", g, outro))

    cadeia = G({f"c{i}": N("Elo", "x") for i in range(100000)},
               [(f"c{i}", "proximo", f"c{i+1}") for i in range(99999)])
    pares.append({"nome": "cadeia", "a": grafo(cadeia), "b": grafo(r2.renomear(cadeia, "k", 5)[0])})

    ids = [("g1_g1b", r1.g1, r1.g1b), ("k33_prisma", r2.regular("k33"), r2.regular("prisma")),
           ("k33_k33", r2.regular("k33"), r2.renomear(r2.regular("k33"), "z", 1)[0])]
    identidades = [{"nome": n, "a": grafo(a), "b": grafo(b), "iguais": c.identidade(a) == c.identidade(b)}
                   for n, a, b in ids]

    g = r2.aleatorio(50000, 70000, 21)
    adj = {v: [] for v in g[0]}
    for x, _, y in g[1]:
        adj[x].append(y)
        adj[y].append(x)
    alvo = max(adj, key=lambda v: len(adj[v]))
    return {"pares": pares, "identidades": identidades, "incremental": {"g": grafo(g), "alvo": alvo}}


if len(sys.argv) > 2:
    with open(sys.argv[2]) as f:
        dados = json.load(f)
    saida = {"pares": [par(p["nome"], de_json(p["a"]), de_json(p["b"])) for p in dados["pares"]]}
else:
    saida = casos()
json.dump(saida, sys.stdout, ensure_ascii=False)
