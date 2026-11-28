//! Primitivo: correspondência estrutural em níveis ("dois modos + Merkle").
//! Port de oraculo/rodada6.py; os nomes seguem o oráculo.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet, VecDeque};

use sha2::{Digest, Sha256};

pub const NIVEIS: [u8; 4] = [0, 1, 2, 3];
pub const TAU: f64 = 0.8;

#[derive(Clone, Debug)]
pub struct No {
    pub tipo: String,
    pub valor: Option<String>,
}

/// Grafo rotulado dirigido. Os índices seguem a ordem dos ids.
#[derive(Clone, Debug, Default)]
pub struct Grafo {
    pub ids: Vec<String>,
    pub nos: Vec<No>,
    pub arestas: Vec<(usize, String, usize)>,
}

impl Grafo {
    pub fn novo(mut nos: Vec<(String, No)>, arestas: Vec<(String, String, String)>) -> Grafo {
        nos.sort_by(|a, b| a.0.cmp(&b.0));
        let indice: HashMap<&str, usize> = nos.iter().enumerate().map(|(i, (id, _))| (id.as_str(), i)).collect();
        let arestas = arestas.iter().map(|(a, r, b)| (indice[a.as_str()], r.clone(), indice[b.as_str()])).collect();
        let (ids, nos) = nos.into_iter().unzip();
        Grafo { ids, nos, arestas }
    }

    pub fn len(&self) -> usize {
        self.nos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nos.is_empty()
    }
}

/// Mapeamento de índices de `a` para índices de `b`.
pub type Mapa = Vec<Option<usize>>;

type Cor = u64;

fn h(partes: &[&[u8]]) -> Cor {
    let mut s = Sha256::new();
    for p in partes {
        s.update((p.len() as u64).to_le_bytes());
        s.update(p);
    }
    u64::from_be_bytes(s.finalize()[..8].try_into().unwrap())
}

fn rotulo(no: &No, nivel: u8) -> String {
    match nivel {
        0 => format!("{}={}", no.tipo, no.valor.as_deref().unwrap_or("None")),
        1 => no.tipo.clone(),
        _ => "*".into(),
    }
}

fn rel(r: &str, nivel: u8) -> &str {
    if nivel <= 2 {
        r
    } else {
        "*"
    }
}

/// Vizinhanças num nível: sai[v] e entra[v] como (código da relação, outro nó).
struct Adj {
    sai: Vec<Vec<(Cor, usize)>>,
    entra: Vec<Vec<(Cor, usize)>>,
    rotulos: Vec<Cor>,
}

impl Adj {
    fn novo(g: &Grafo, nivel: u8) -> Adj {
        let mut sai = vec![Vec::new(); g.len()];
        let mut entra = vec![Vec::new(); g.len()];
        for (x, r, y) in &g.arestas {
            let r = h(&[rel(r, nivel).as_bytes()]);
            sai[*x].push((r, *y));
            entra[*y].push((r, *x));
        }
        let rotulos = g.nos.iter().map(|n| h(&[rotulo(n, nivel).as_bytes()])).collect();
        Adj { sai, entra, rotulos }
    }
}

fn combinar(base: Cor, mut viz: Vec<(u8, Cor, Cor)>) -> Cor {
    viz.sort_unstable();
    let mut buf = Vec::with_capacity(viz.len() * 17);
    for (d, r, c) in viz {
        buf.push(d);
        buf.extend_from_slice(&r.to_le_bytes());
        buf.extend_from_slice(&c.to_le_bytes());
    }
    h(&[&base.to_le_bytes(), &buf])
}

/// Uma passada topológica iterativa. `None` = está num ciclo ou depende de um.
/// Devolve também a posição de cada nó na ordem topológica.
fn passada(
    rotulos: &[Cor],
    filhos: &[Vec<(Cor, usize)>],
    pais: &[Vec<(Cor, usize)>],
) -> (Vec<Option<Cor>>, Vec<usize>) {
    let n = rotulos.len();
    let mut pend: Vec<usize> = filhos.iter().map(Vec::len).collect();
    let mut fila: Vec<usize> = (0..n).filter(|v| pend[*v] == 0).collect();
    let mut hs: Vec<Option<Cor>> = vec![None; n];
    let mut ordem = vec![usize::MAX; n];
    let mut passo = 0;
    while let Some(v) = fila.pop() {
        let viz = filhos[v].iter().map(|(r, u)| (0, *r, hs[*u].unwrap())).collect();
        hs[v] = Some(combinar(rotulos[v], viz));
        ordem[v] = passo;
        passo += 1;
        for (_, p) in &pais[v] {
            pend[*p] -= 1;
            if pend[*p] == 0 {
                fila.push(*p);
            }
        }
    }
    (hs, ordem)
}

fn cor_merkle(rotulo: Cor, sai: Option<Cor>, entra: Option<Cor>) -> Cor {
    h(&[
        &rotulo.to_le_bytes(),
        &[sai.is_some() as u8],
        &sai.unwrap_or(0).to_le_bytes(),
        &[entra.is_some() as u8],
        &entra.unwrap_or(0).to_le_bytes(),
    ])
}

fn merkle(adj: &Adj) -> Vec<Cor> {
    let (sai, _) = passada(&adj.rotulos, &adj.sai, &adj.entra);
    let (entra, _) = passada(&adj.rotulos, &adj.entra, &adj.sai);
    (0..adj.rotulos.len()).map(|v| cor_merkle(adj.rotulos[v], sai[v], entra[v])).collect()
}

fn rodada_wl(adj: &Adj, cor: &[Cor]) -> Vec<Cor> {
    (0..cor.len())
        .map(|v| {
            let viz = adj.sai[v]
                .iter()
                .map(|(r, u)| (1, *r, cor[*u]))
                .chain(adj.entra[v].iter().map(|(r, u)| (2, *r, cor[*u])))
                .collect();
            combinar(cor[v], viz)
        })
        .collect()
}

/// Cores por profundidade (inicial + 3 rodadas).
fn historico(adj: &Adj, inicial: Vec<Cor>) -> Vec<Vec<Cor>> {
    let mut out = vec![inicial];
    for _ in 0..3 {
        let prox = rodada_wl(adj, out.last().unwrap());
        out.push(prox);
    }
    out
}

/// Casa, do padrão mais fundo ao mais raso, os nós ainda livres de mesma cor.
fn casar(ha: &[Vec<Cor>], hb: &[Vec<Cor>], m: &mut Mapa, usado: &mut [bool]) {
    for t in (0..ha.len()).rev() {
        let mut grupos: HashMap<Cor, VecDeque<usize>> = HashMap::new();
        for (w, c) in hb[t].iter().enumerate() {
            if !usado[w] {
                grupos.entry(*c).or_default().push_back(w);
            }
        }
        for v in 0..m.len() {
            if m[v].is_none() {
                if let Some(w) = grupos.get_mut(&ha[t][v]).and_then(VecDeque::pop_front) {
                    m[v] = Some(w);
                    usado[w] = true;
                }
            }
        }
    }
}

/// `propor(a, b, nivel)`: Merkle + WL; o que não casar é completado pelo WL simples.
pub fn propor(a: &Grafo, b: &Grafo, nivel: u8) -> Mapa {
    let (aa, ab) = (Adj::novo(a, nivel), Adj::novo(b, nivel));
    let mut m: Mapa = vec![None; a.len()];
    let mut usado = vec![false; b.len()];
    casar(&historico(&aa, merkle(&aa)), &historico(&ab, merkle(&ab)), &mut m, &mut usado);
    if m.iter().any(Option::is_none) {
        casar(&historico(&aa, aa.rotulos.clone()), &historico(&ab, ab.rotulos.clone()), &mut m, &mut usado);
    }
    m
}

pub fn similaridade(a: &Grafo, b: &Grafo, m: &Mapa, nivel: u8) -> f64 {
    let eb: HashSet<(usize, &str, usize)> = b.arestas.iter().map(|(x, r, y)| (*x, rel(r, nivel), *y)).collect();
    let pe = a
        .arestas
        .iter()
        .filter(|(x, r, y)| matches!((m[*x], m[*y]), (Some(p), Some(q)) if eb.contains(&(p, rel(r, nivel), q))))
        .count();
    let (mut num, mut den) = (pe, a.arestas.len().max(b.arestas.len()));
    if nivel < 2 {
        num += (0..a.len())
            .filter(|v| matches!(m[*v], Some(w) if rotulo(&a.nos[*v], nivel) == rotulo(&b.nos[w], nivel)))
            .count();
        den += a.len().max(b.len());
    }
    if den == 0 {
        1.0
    } else {
        num as f64 / den as f64
    }
}

#[derive(Clone, Debug)]
pub struct Correspondencia {
    pub nivel: u8,
    pub similaridade: f64,
    /// (s - tau) / (1 - tau), com 3 casas; 1.0 quando tau = 1.
    pub folga: f64,
    pub mapa: Mapa,
}

/// Correspondência num nível, se a similaridade alcança `tau`.
pub fn no_nivel(a: &Grafo, b: &Grafo, nivel: u8, tau: f64) -> Option<Correspondencia> {
    let mapa = propor(a, b, nivel);
    if mapa.iter().all(Option::is_none) {
        return None;
    }
    let s = similaridade(a, b, &mapa, nivel);
    if s < tau {
        return None;
    }
    let folga = if tau >= 1.0 { 1.0 } else { ((s - tau) / (1.0 - tau) * 1000.0).round() / 1000.0 };
    Some(Correspondencia { nivel, similaridade: s, folga, mapa })
}

/// Tenta do nível mais concreto e sobe só com quebra.
pub fn subir(a: &Grafo, b: &Grafo, tau: f64) -> Option<Correspondencia> {
    NIVEIS.iter().find_map(|n| no_nivel(a, b, *n, tau))
}

// ------------------------------------------------------------ identidade

fn distintas(cor: &[Cor]) -> usize {
    cor.iter().collect::<HashSet<_>>().len()
}

fn refinar(adj: &Adj, mut cor: Vec<Cor>) -> Vec<Cor> {
    let mut k = distintas(&cor);
    for _ in 0..8 {
        cor = rodada_wl(adj, &cor);
        let k2 = distintas(&cor);
        if k2 == k {
            break;
        }
        k = k2;
    }
    cor
}

type Certificado = (Vec<String>, Vec<(usize, String, usize)>);

/// Nós com a mesma vizinhança são trocáveis entre si: basta tentar um.
fn assinatura_local(adj: &Adj, v: usize) -> (Cor, Vec<(Cor, usize)>, Vec<(Cor, usize)>) {
    let mut s = adj.sai[v].clone();
    let mut e = adj.entra[v].clone();
    s.sort_unstable();
    e.sort_unstable();
    (adj.rotulos[v], s, e)
}

/// Individualização-refinamento até a partição ficar discreta.
fn certificado(g: &Grafo, nivel: u8, adj: &Adj, cor: Vec<Cor>) -> Certificado {
    let cor = refinar(adj, cor);
    let mut celulas: BTreeMap<Cor, Vec<usize>> = BTreeMap::new();
    for (v, c) in cor.iter().enumerate() {
        celulas.entry(*c).or_default().push(v);
    }
    let alvo = celulas.iter().filter(|(_, vs)| vs.len() > 1).min_by_key(|(c, vs)| (vs.len(), **c));
    let Some((_, alvo)) = alvo else {
        let mut ordem: Vec<usize> = (0..g.len()).collect();
        ordem.sort_unstable_by_key(|v| cor[*v]);
        let mut idx = vec![0; g.len()];
        for (i, v) in ordem.iter().enumerate() {
            idx[*v] = i;
        }
        let rotulos = ordem.iter().map(|v| rotulo(&g.nos[*v], nivel)).collect();
        let mut arestas: Vec<_> =
            g.arestas.iter().map(|(x, r, y)| (idx[*x], rel(r, nivel).to_string(), idx[*y])).collect();
        arestas.sort_unstable();
        return (rotulos, arestas);
    };
    let mut vistos = HashSet::new();
    alvo.iter()
        .filter(|v| vistos.insert(assinatura_local(adj, **v)))
        .map(|v| {
            let mut nova = cor.clone();
            nova[*v] = h(&[&cor[*v].to_le_bytes(), b"!"]);
            certificado(g, nivel, adj, nova)
        })
        .min()
        .expect("célula não vazia")
}

/// Grafos isomorfos (no nível) têm o mesmo hash; não isomorfos, hashes diferentes.
pub fn identidade_no_nivel(g: &Grafo, nivel: u8) -> [u8; 32] {
    let adj = Adj::novo(g, nivel);
    let (rotulos, arestas) = certificado(g, nivel, &adj, merkle(&adj));
    let mut s = Sha256::new();
    s.update((rotulos.len() as u64).to_le_bytes());
    for r in rotulos {
        s.update((r.len() as u64).to_le_bytes());
        s.update(r.as_bytes());
    }
    for (x, r, y) in arestas {
        s.update((x as u64).to_le_bytes());
        s.update((r.len() as u64).to_le_bytes());
        s.update(r.as_bytes());
        s.update((y as u64).to_le_bytes());
    }
    s.finalize().into()
}

pub fn identidade(g: &Grafo) -> [u8; 32] {
    identidade_no_nivel(g, 0)
}

// ------------------------------------------------------------ incremental

/// Merkle mantido sob mudança de rótulo, com parada antecipada.
pub struct Merkle {
    adj: Adj,
    sai: Vec<Option<Cor>>,
    entra: Vec<Option<Cor>>,
    ordem_sai: Vec<usize>,
    ordem_entra: Vec<usize>,
    pub cores: Vec<Cor>,
    nivel: u8,
}

impl Merkle {
    pub fn novo(g: &Grafo, nivel: u8) -> Merkle {
        let adj = Adj::novo(g, nivel);
        let (sai, ordem_sai) = passada(&adj.rotulos, &adj.sai, &adj.entra);
        let (entra, ordem_entra) = passada(&adj.rotulos, &adj.entra, &adj.sai);
        let cores = (0..g.len()).map(|v| cor_merkle(adj.rotulos[v], sai[v], entra[v])).collect();
        Merkle { adj, sai, entra, ordem_sai, ordem_entra, cores, nivel }
    }

    /// Troca o rótulo de um nó. Devolve os nós recalculados.
    pub fn mudar(&mut self, v: usize, no: &No) -> HashSet<usize> {
        self.adj.rotulos[v] = h(&[rotulo(no, self.nivel).as_bytes()]);
        let adj = &self.adj;
        let mut tocados = HashSet::from([v]);
        propagar(v, &adj.rotulos, &adj.sai, &adj.entra, &self.ordem_sai, &mut self.sai, &mut tocados);
        propagar(v, &adj.rotulos, &adj.entra, &adj.sai, &self.ordem_entra, &mut self.entra, &mut tocados);
        for u in &tocados {
            self.cores[*u] = cor_merkle(adj.rotulos[*u], self.sai[*u], self.entra[*u]);
        }
        tocados
    }
}

/// Recalcula subindo pelos dependentes, em ordem topológica, e para onde o hash não muda.
fn propagar(
    v: usize,
    rotulos: &[Cor],
    filhos: &[Vec<(Cor, usize)>],
    pais: &[Vec<(Cor, usize)>],
    ordem: &[usize],
    hs: &mut [Option<Cor>],
    tocados: &mut HashSet<usize>,
) {
    if hs[v].is_none() {
        return; // em ciclo: não há Merkle, só o rótulo muda
    }
    let mut fila = BinaryHeap::from([Reverse((ordem[v], v))]);
    let mut vistos = HashSet::from([v]);
    while let Some(Reverse((_, u))) = fila.pop() {
        tocados.insert(u);
        let viz = filhos[u].iter().map(|(r, w)| (0, *r, hs[*w].unwrap())).collect();
        let novo = Some(combinar(rotulos[u], viz));
        if novo == hs[u] {
            continue;
        }
        hs[u] = novo;
        for (_, p) in &pais[u] {
            if hs[*p].is_some() && vistos.insert(*p) {
                fila.push(Reverse((ordem[*p], *p)));
            }
        }
    }
}
