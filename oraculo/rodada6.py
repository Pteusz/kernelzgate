"""Rodada 6: refinamento de cores em dois modos + hash-consing topologico (Merkle)."""
import json, time, signal
import harness as r1, rodada2 as r2, rodada3 as r3
from harness import rotulo, rel, h, G, N, NIVEIS

def merkle(g, nivel):
    """Hash de tudo o que vem depois (sai) e antes (entra) de cada no, em ordem topologica.
    Nos em ciclo ficam sem Merkle (marcados). Iterativo: sem recursao."""
    nos, ars = g
    sai = {v: [] for v in nos}; entra = {v: [] for v in nos}
    for x, r, y in ars:
        sai[x].append((rel(r, nivel), y)); entra[y].append((rel(r, nivel), x))
    def passada(filhos, pais):
        pend = {v: len(filhos[v]) for v in nos}
        fila = [v for v in nos if pend[v] == 0]; hs = {}
        while fila:
            v = fila.pop()
            hs[v] = h(rotulo(nos[v], nivel) + str(sorted((r, hs[u]) for r, u in filhos[v])))
            for _, p in pais[v]:
                pend[p] -= 1
                if pend[p] == 0: fila.append(p)
        return hs                                  # quem ficou fora esta num ciclo ou acima de um
    m_sai, m_entra = passada(sai, entra), passada(entra, sai)
    return {v: h(rotulo(nos[v], nivel) + "|" + m_sai.get(v, "ciclo") + "|" + m_entra.get(v, "ciclo")) for v in nos}

class WLMerkle(r2.WL):
    def hist(self, g, nivel, iters=3):
        nos, ars = g
        cor = merkle(g, nivel); out = [cor]
        for _ in range(iters):
            viz = {v: [] for v in nos}
            for x, r, y in ars:
                viz[x].append(("o", rel(r, nivel), cor[y])); viz[y].append(("i", rel(r, nivel), cor[x]))
            cor = {v: h(cor[v] + str(sorted(viz[v]))) for v in nos}; out.append(cor)
        return out

class IRMerkle(r3.WLIndividualizacao):
    def identidade(self, g):
        adj = self._adj(g, 0)
        return h(self._cert(g, adj, merkle(g, 0)))

class Combo2:
    nome = "Dois modos + hash-consing topologico (Merkle)"
    def __init__(self): self.ir, self.wlm, self.wl = IRMerkle(), WLMerkle(), r2.WL()
    def identidade(self, g): return self.ir.identidade(g)
    def propor(self, a, b, nivel):
        m = self.wlm.propor(a, b, nivel)
        # completa o que o Merkle nao casou com o WL simples (estavel sob ruido)
        ha, hb = self.wl.hist(a, nivel), self.wl.hist(b, nivel)
        livres = set(b[0]) - set(m.values())
        for t in range(len(ha) - 1, -1, -1):
            grupos = {}
            for w in sorted(livres): grupos.setdefault(hb[t][w], []).append(w)
            for v in sorted(a[0]):
                if v in m: continue
                c = grupos.get(ha[t][v])
                if c: w = c.pop(0); m[v] = w; livres.discard(w)
        return m

if __name__ == "__main__":
    res = {}
    # suite das rodadas 3 e 4
    r3.CANDIDATOS = [Combo2()]
    suite = r3.rodar()[0]
    c = Combo2()
    def subir_tau(a, b, tau):
        for n in NIVEIS:
            m = c.propor(a, b, n)
            if not m: continue
            s = r3.similaridade(a, b, m, n)
            if s >= tau: return {"nivel": n, "folga": 1.0 if tau == 1 else round((s - tau) / (1 - tau), 3)}
        return None
    def escolher(pecas, tau):
        rs = [(nm, subir_tau(r1.encaixe, p, tau)) for nm, p in pecas]
        rs = [(nm, x) for nm, x in rs if x]
        if not rs: return None
        nm, x = min(rs, key=lambda t: (t[1]["nivel"], -t[1]["folga"])); return [nm, x["nivel"]]
    A, B, E = ("A", r1.pecaA), ("B", r1.pecaB), ("estranha", r1.estranha)
    suite["C3a"] = (escolher([A, B, E], .8) == ["A", 0] and escolher([B, E], .8) == ["estranha", 0]
                    and escolher([B], .8) == ["B", 2])
    suite["C3b"] = (escolher([A, B, E], 1) == ["A", 0] and escolher([B, E], 1) == ["B", 2]
                    and subir_tau(r1.encaixe, r1.estranha, 1) is None)
    res["suite"] = suite

    # profundo
    signal.signal(signal.SIGALRM, lambda *_: (_ for _ in ()).throw(TimeoutError()))
    def medir(f):
        t0 = time.perf_counter(); signal.alarm(60)
        try: r = f(); signal.alarm(0); return r, round(time.perf_counter() - t0, 2), None
        except TimeoutError: return None, 60.0, "passou de 60 s"
        except RecursionError: signal.alarm(0); return None, round(time.perf_counter() - t0, 2), "estourou a pilha"
    n = 100000
    cadeia = G({f"c{i}": N("Elo", "x") for i in range(n)}, [(f"c{i}", "proximo", f"c{i+1}") for i in range(n - 1)])
    copia, _ = r2.renomear(cadeia, "k", 5)
    _, s_id, e_id = medir(lambda: c.identidade(cadeia))
    rm, s_m, e_m = medir(lambda: r3.subir(c, cadeia, copia))
    res["profundo"] = {"identidade_s": s_id, "identidade_erro": e_id, "mapeamento_s": s_m, "mapeamento_erro": e_m,
                       "mapeamento": rm and {"nivel": rm["nivel"], "folga": rm["folga"]}}
    res["profundo"]["passou"] = bool(e_id is None and s_id < 10 and e_m is None and s_m < 10 and rm
                                     and rm["nivel"] == 0 and rm["folga"] == 1.0)

    # incremental (Merkle): recalcula ancestrais + descendentes do no mudado, depois a bola de 3 saltos
    g = r2.aleatorio(50000, 70000, 21)
    nos, ars = g
    adj = {v: [] for v in nos}; sai = {v: [] for v in nos}; entra = {v: [] for v in nos}
    for x, r, y in ars:
        adj[x].append(y); adj[y].append(x); sai[x].append(y); entra[y].append(x)
    alvo = max(adj, key=lambda v: len(adj[v]))
    def alcance(viz, v):
        vista, pilha = {v}, [v]
        while pilha:
            for u in viz[pilha.pop()]:
                if u not in vista: vista.add(u); pilha.append(u)
        return vista
    wlm = WLMerkle()
    antes = wlm.hist(g, 0)
    nos[alvo] = N("T9", "mudou")
    t0 = time.perf_counter(); depois = wlm.hist(g, 0); t_cheio = time.perf_counter() - t0
    afetados_merkle = alcance(entra, alvo) | alcance(sai, alvo)
    bola = set(afetados_merkle)
    for _ in range(3): bola |= {u for v in bola for u in adj[v]}
    mudaram = {v for v in nos if antes[-1][v] != depois[-1][v]}
    res["incremental"] = {
        "nos_no_grafo": len(nos),
        "identidades_que_mudaram_de_fato": len(mudaram),
        "ancestrais_mais_descendentes": len(afetados_merkle),
        "limite_registrado": len(bola),
        "mudancas_dentro_do_limite": mudaram <= bola,
        "ms_recalculo_completo": round(t_cheio * 1000)}
    print(json.dumps(res, ensure_ascii=False, indent=1))
    json.dump(res, open("/home/claude/primitivo/resultado_rodada6.json", "w"), indent=2, ensure_ascii=False)
