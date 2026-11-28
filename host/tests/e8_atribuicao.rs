mod comum;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use kernelzgate::base::{Base, Evento, HOST};
use kernelzgate::instancia::{Instancia, ARQUIVO_BASE, ARQUIVO_CONFIG};
use kernelzgate::motor::Motor;
use kernelzgate::nucleo::{Carimbo, Entrada, Saida};
use kernelzgate::placar::{NAO_VOLTOU, SEM_ATRIBUICAO};
use kernelzgate::replay::replay;
use kernelzgate::unidade::Unidade;

const CADEIA: [&str; 3] = ["cadeia-a", "cadeia-b", "cadeia-c"];

fn hash(unidade: &str) -> String {
    let bytes = std::fs::read(comum::wasm(unidade)).unwrap();
    Unidade::carregar(&Motor::novo().unwrap(), &bytes).unwrap().hash.clone()
}

fn eventos(pasta: &Path) -> Vec<Evento> {
    Base::abrir(&pasta.join(ARQUIVO_BASE), "i").unwrap().eventos(u64::MAX).unwrap()
}

fn carimbos(eventos: &[Evento], resultado: &str) -> Vec<(u64, Carimbo)> {
    eventos
        .iter()
        .filter(|e| e.dono == HOST && e.chave == "carimbo")
        .map(|e| (e.origem, serde_json::from_slice::<Carimbo>(&e.valor).unwrap()))
        .filter(|c| c.1.resultado == resultado)
        .collect()
}

/// Três janelas de 10; os emissores da terceira são outros.
fn queda(nome: &str, unidades: &[&str]) -> (comum::Temp, PathBuf, Instancia) {
    let temp = comum::Temp::nova(nome);
    let pasta = comum::instancia(&temp, "i", unidades);
    std::fs::write(pasta.join(ARQUIVO_CONFIG), "{\"janela\": 10}").unwrap();
    let mut i = Instancia::abrir(Motor::novo().unwrap(), &pasta).unwrap();
    for emissores in ["abcde", "abcde", "fghij"] {
        for emissor in emissores.chars().chain(emissores.chars()) {
            let e = Entrada { emissor: emissor.into(), tipo: "t".into(), carga: Vec::new() };
            assert_eq!(i.entrada(&e).unwrap().1, Saida::Ok(b"inicio".to_vec()));
        }
    }
    (temp, pasta, i)
}

#[test]
fn so_a_menor_folga_paga() {
    let mut unidades = CADEIA.to_vec();
    unidades.push("verificador-por-marca");
    let (_temp, pasta, mut i) = queda("cadeia", &unidades);
    let todos = eventos(&pasta);
    let descontos = carimbos(&todos, NAO_VOLTOU);
    // Dez entradas não voltaram: um desconto por entrada, sempre de B no posto de A.
    assert_eq!(descontos.len(), 10);
    let (a, b) = (hash("cadeia-a"), hash("cadeia-b"));
    for (_, c) in &descontos {
        assert_eq!((c.consumidor.as_ref(), c.ocupante.as_ref()), (Some(&a), Some(&b)));
    }
    assert!(carimbos(&todos, SEM_ATRIBUICAO).is_empty());
    let placar = i.nucleo.placar().unwrap();
    let mut latentes = BTreeSet::new();
    for (posto, ocupacao) in &placar.postos {
        for (u, contador) in &ocupacao.contadores {
            if placar.latente(posto, u) {
                latentes.insert(u.clone());
            } else {
                assert!(*contador > 0.0, "{posto:?} {u} perdeu contador");
            }
        }
    }
    assert_eq!(latentes, BTreeSet::from([b]));
    replay(Motor::novo().unwrap(), &pasta, u64::MAX).unwrap();
}

#[test]
fn sem_verificador_ninguem_paga() {
    let (_temp, pasta, mut i) = queda("sem-verificador", &CADEIA);
    let todos = eventos(&pasta);
    assert!(carimbos(&todos, NAO_VOLTOU).is_empty());
    let placar = i.nucleo.placar().unwrap();
    assert!(placar.postos.values().all(|o| o.contadores.values().all(|c| *c > 0.0)));
    // Um carimbo por entrada que não voltou, com a origem dela.
    let entradas: Vec<u64> =
        todos.iter().filter(|e| e.dono == HOST && e.chave == "entrada").map(|e| e.seq).collect();
    let origens: Vec<u64> = carimbos(&todos, SEM_ATRIBUICAO).iter().map(|c| c.0).collect();
    assert_eq!(origens, entradas[10..20]);
    replay(Motor::novo().unwrap(), &pasta, u64::MAX).unwrap();
}
