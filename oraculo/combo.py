import json, rodada2 as r2, rodada3 as r3
class Combo:
    nome = "Refinamento de cores em dois modos (identidade: individualizacao; mapeamento: WL por profundidade)"
    def __init__(self): self.ir, self.wl = r3.WLIndividualizacao(), r2.WL()
    def identidade(self, g): return self.ir.identidade(g)
    def propor(self, a, b, n): return self.wl.propor(a, b, n)
if __name__ == "__main__":
    r3.CANDIDATOS = [Combo()]
    t = r3.rodar()
    json.dump(t, open("resultado_rodada3_combo.json", "w"), indent=2, ensure_ascii=False)
    print(json.dumps(t[0], ensure_ascii=False))
