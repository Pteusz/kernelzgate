mod comum;
#[path = "comum/oraculo.rs"]
mod oraculo;

use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use kernelzgate::primitivo::*;
use serde_json::Value;

fn casos() -> &'static Value {
    static C: OnceLock<Value> = OnceLock::new();
    C.get_or_init(|| oraculo::rodar(None))
}

fn esperado(arquivo: &str) -> Value {
    let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../oraculo/");
    serde_json::from_slice(&std::fs::read(format!("{p}{arquivo}")).unwrap()).unwrap()
}

fn par(nome: &str) -> (Grafo, Grafo) {
    let p = casos()["pares"].as_array().unwrap().iter().find(|p| p["nome"] == nome).unwrap();
    (oraculo::grafo(&p["a"]), oraculo::grafo(&p["b"]))
}

fn fecha(nome: &str, tau: f64) -> Option<Correspondencia> {
    let (a, b) = par(nome);
    subir(&a, &b, tau)
}

/// Escolha por saliência entre peças do C3: (nome, nível).
fn escolher(pecas: &[&str], tau: f64) -> Option<(String, u8)> {
    pecas
        .iter()
        .filter_map(|p| fecha(&format!("C3_{p}"), tau).map(|c| (p.to_string(), c)))
        .min_by(|a, b| (a.1.nivel, -a.1.folga).partial_cmp(&(b.1.nivel, -b.1.folga)).unwrap())
        .map(|(p, c)| (p, c.nivel))
}

fn escolha(v: &Value) -> Option<(String, u8)> {
    Some((v[0].as_str()?.to_string(), v[1].as_u64()? as u8))
}

#[test]
fn mapeamentos_identicos_aos_do_oraculo() {
    let mut n = 0;
    for p in casos()["pares"].as_array().unwrap().iter().filter(|p| p["nome"] != "cadeia") {
        oraculo::conferir(p, &oraculo::grafo(&p["a"]), &oraculo::grafo(&p["b"]));
        n += 1;
    }
    assert!(n >= 78, "{n} pares");
}

#[test]
fn identidade_c1_c1b() {
    for p in casos()["identidades"].as_array().unwrap() {
        let (a, b) = (oraculo::grafo(&p["a"]), oraculo::grafo(&p["b"]));
        assert_eq!(identidade(&a) == identidade(&b), p["iguais"].as_bool().unwrap(), "{}", p["nome"]);
    }
    let (a, b) = par("C1");
    assert_eq!(identidade(&a), identidade(&b));
    assert_eq!(subir(&a, &b, TAU).unwrap().nivel, 0);
}

#[test]
fn casos_c2_a_c9() {
    // C2: a peça nova compatível é mais saliente que a antiga incompatível.
    let nova = fecha("C2_nova", TAU).unwrap();
    assert!(fecha("C2_antiga", TAU).is_none_or(|a| (nova.nivel, -nova.folga) < (a.nivel, -a.folga)));
    // C4
    assert!(fecha("C4", TAU).is_none());
    // C5
    let e = esperado("esperado.json")["C5"].clone();
    let (a, b) = par("C5");
    let r = subir(&a, &b, TAU).unwrap();
    let mapa: BTreeMap<String, String> = serde_json::from_value(e["mapeamento"].clone()).unwrap();
    assert_eq!(r.nivel as u64, e["nivel"].as_u64().unwrap());
    assert_eq!(oraculo::por_ids(&a, &b, &r.mapa), mapa);
    let (sem, b2) = par("C5_sem_rotulos");
    let r2 = subir(&sem, &b2, TAU).unwrap();
    assert_eq!((r2.nivel, oraculo::por_ids(&sem, &b2, &r2.mapa)), (r.nivel, mapa));
    // C6: círculo x elipse fecham pelo tipo; só os valores diferem.
    let (a, b) = par("C6");
    let r = subir(&a, &b, TAU).unwrap();
    assert_eq!(r.nivel, 1);
    assert!(r.mapa.iter().enumerate().all(|(v, w)| a.nos[v].tipo == b.nos[w.unwrap()].tipo));
    // C7
    assert_eq!(fecha("C7", TAU).unwrap().nivel, 0);
    // C8: folga graduada, sem subir de nível por ruído.
    let serie: Vec<_> = (0..5).map(|k| fecha(&format!("C8_k{k}"), TAU)).collect();
    let nivel0: Vec<f64> = serie.iter().map(|s| s.as_ref().filter(|c| c.nivel == 0).map_or(0.0, |c| c.folga)).collect();
    assert!(serie[1].as_ref().is_some_and(|c| c.nivel == 0));
    assert!(serie[2].as_ref().is_some_and(|c| c.nivel == 0));
    assert!(serie[4].is_none());
    assert!(serie.iter().flatten().all(|c| c.nivel == 0));
    assert!(nivel0.windows(2).all(|w| w[0] >= w[1]), "{nivel0:?}");
    // C9: determinismo.
    let (a, b) = par("C8_k0");
    let (x, y) = (subir(&a, &b, TAU).unwrap(), subir(&a, &b, TAU).unwrap());
    assert_eq!((x.nivel, x.folga, x.mapa), (y.nivel, y.folga, y.mapa));
}

/// C3 vale pela versão da rodada 4 (C3a/C3b), que substituiu o C3 original.
#[test]
fn c3a_c3b() {
    let e = esperado("esperado4.json");
    let a = &e["C3a_tau_0.8"];
    assert_eq!(escolher(&["A", "B", "estranha"], 0.8), escolha(&a["com_A"]));
    assert_eq!(escolher(&["B", "estranha"], 0.8), escolha(&a["sem_A"]));
    assert!(fecha("C3_estranha", 0.8).unwrap().folga < 1.0);
    assert_eq!(escolher(&["B"], 0.8), escolha(&a["sem_A_e_sem_estranha"]));
    let b = &e["C3b_tau_1.0_sem_excedente"];
    assert_eq!(escolher(&["A", "B", "estranha"], 1.0), escolha(&b["com_A"]));
    assert_eq!(escolher(&["B", "estranha"], 1.0), escolha(&b["sem_A"]));
    assert!(fecha("C3_estranha", 1.0).is_none());
}

fn cronometrar<T>(nome: &str, limite: Duration, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let r = f();
    let d = t.elapsed();
    println!("{nome}: {d:?} (limite {limite:?})");
    assert!(d < limite, "{nome} levou {d:?}");
    r
}

#[test]
fn custo_5000_nos() {
    let (a, b) = par("custo_5000");
    assert_eq!((a.len(), b.len()), (5000, 5000));
    let limite = Duration::from_millis(500);
    let r = cronometrar("5000: correspondência", limite, || subir(&a, &b, TAU)).unwrap();
    assert_eq!(r.nivel, 0);
    let ia = cronometrar("5000: identidade", limite, || identidade(&a));
    assert_eq!(ia, identidade(&b));
}

#[test]
fn cadeia_de_100_mil_nos() {
    let (a, b) = par("cadeia");
    assert_eq!(a.len(), 100_000);
    let limite = Duration::from_secs(2);
    let ia = cronometrar("cadeia: identidade", limite, || identidade(&a));
    let r = cronometrar("cadeia: correspondência", limite, || subir(&a, &b, TAU)).unwrap();
    assert_eq!((r.nivel, r.folga), (0, 1.0));
    assert_eq!(ia, identidade(&b));
}

fn alcance(viz: &[Vec<usize>], v: usize) -> HashSet<usize> {
    let (mut vista, mut pilha) = (HashSet::from([v]), vec![v]);
    while let Some(x) = pilha.pop() {
        for u in &viz[x] {
            if vista.insert(*u) {
                pilha.push(*u);
            }
        }
    }
    vista
}

#[test]
fn incremental_com_parada_antecipada() {
    let c = &casos()["incremental"];
    let mut g = oraculo::grafo(&c["g"]);
    let alvo = g.ids.iter().position(|i| i == c["alvo"].as_str().unwrap()).unwrap();
    let mut sai = vec![Vec::new(); g.len()];
    let mut entra = vec![Vec::new(); g.len()];
    let mut adj = vec![Vec::new(); g.len()];
    for (x, _, y) in &g.arestas {
        sai[*x].push(*y);
        entra[*y].push(*x);
        adj[*x].push(*y);
        adj[*y].push(*x);
    }
    let mut m = Merkle::novo(&g, 0);
    let antes = m.cores.clone();

    // Rótulo igual: o hash não muda e nada além do próprio nó é recalculado.
    assert_eq!(m.mudar(alvo, &g.nos[alvo].clone()).len(), 1);
    assert_eq!(m.cores, antes);

    let novo = No { tipo: "T9".into(), valor: Some("mudou".into()) };
    let tocados = m.mudar(alvo, &novo);
    g.nos[alvo] = novo;
    let completo = Merkle::novo(&g, 0);
    assert_eq!(m.cores, completo.cores, "incremental difere do recálculo completo");

    let mut bola: HashSet<usize> = alcance(&entra, alvo).union(&alcance(&sai, alvo)).copied().collect();
    for _ in 0..3 {
        let borda: Vec<usize> = bola.iter().flat_map(|v| adj[*v].iter().copied()).collect();
        bola.extend(borda);
    }
    assert!(tocados.is_subset(&bola));
    let mudaram: HashSet<usize> = (0..g.len()).filter(|v| antes[*v] != completo.cores[*v]).collect();
    assert!(mudaram.is_subset(&tocados));
    println!("incremental: {} recalculados, {} mudaram, {} nós", tocados.len(), mudaram.len(), g.len());
}

/// Numa cadeia, a mudança sobe aos dependentes e desce pela outra direção.
#[test]
fn incremental_numa_cadeia() {
    let elo = || No { tipo: "Elo".into(), valor: Some("x".into()) };
    let nos = (0..1000).map(|i| (format!("c{i:04}"), elo())).collect();
    let arestas = (0..999).map(|i| (format!("c{i:04}"), "p".into(), format!("c{:04}", i + 1))).collect();
    let mut g = Grafo::novo(nos, arestas);
    let mut m = Merkle::novo(&g, 0);
    let novo = No { tipo: "Elo".into(), valor: Some("y".into()) };
    assert_eq!(m.mudar(500, &novo).len(), 1000);
    g.nos[500] = novo;
    assert_eq!(m.cores, Merkle::novo(&g, 0).cores);
}

/// Muitos alvos espalhados (partes cíclicas e acíclicas), um de cada vez.
#[test]
fn incremental_em_varios_alvos() {
    let mut g = oraculo::grafo(&casos()["incremental"]["g"]);
    let mut m = Merkle::novo(&g, 0);
    let (mut maior, mut gasto) = (0, Duration::ZERO);
    let inicio = Instant::now();
    Merkle::novo(&g, 0);
    let completo = inicio.elapsed();
    for i in 0..40 {
        let v = i * (g.len() / 40);
        let novo = No { tipo: "T9".into(), valor: Some(format!("mudou {i}")) };
        let t = Instant::now();
        maior = maior.max(m.mudar(v, &novo).len());
        gasto += t.elapsed();
        g.nos[v] = novo;
    }
    assert_eq!(m.cores, Merkle::novo(&g, 0).cores);
    println!("incremental: até {maior} recalculados; média {:?} contra {completo:?} do completo", gasto / 40);
    assert!(maior > 1, "nenhum alvo exercitou a propagação");
    assert!(gasto / 40 < completo / 20, "acima de 5% do recálculo completo");
}
