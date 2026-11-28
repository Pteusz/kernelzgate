mod comum;

use std::path::{Path, PathBuf};

use kernelzgate::base::{Base, HOST};
use kernelzgate::instancia::{Instancia, ARQUIVO_BASE, ARQUIVO_CONFIG};
use kernelzgate::juiz::VERIFICAR;
use kernelzgate::motor::Motor;
use kernelzgate::nucleo::{Carimbo, Entrada, Saida, TRATAR_ENTRADA};
use kernelzgate::placar::{Posto, NAO_VOLTOU, SEM_ATRIBUICAO};
use kernelzgate::replay::replay;

const APROVA: &str = "verificador-que-aprova-tudo";

fn instancia(nome: &str, janela: Option<usize>) -> (comum::Temp, PathBuf) {
    let temp = comum::Temp::nova(nome);
    let pasta = comum::instancia(&temp, "i", &["eco", APROVA]);
    if let Some(n) = janela {
        std::fs::write(pasta.join(ARQUIVO_CONFIG), format!("{{\"janela\": {n}}}")).unwrap();
    }
    (temp, pasta)
}

fn abrir(pasta: &Path) -> Instancia {
    Instancia::abrir(Motor::novo().unwrap(), pasta).unwrap()
}

/// Uma janela de 10: cinco emissores, duas vezes cada. A saída é "lixo".
fn janela(i: &mut Instancia, emissores: &str, tipo: &str) {
    for _ in 0..2 {
        for emissor in emissores.chars() {
            let e = Entrada { emissor: emissor.into(), tipo: tipo.into(), carga: b"lixo".to_vec() };
            assert!(matches!(i.entrada(&e).unwrap().1, Saida::Ok(_)));
        }
    }
}

/// Entradas dadas como não voltadas, com ou sem de quem descontar.
fn atribuidos(pasta: &Path) -> Vec<Carimbo> {
    let base = Base::abrir(&pasta.join(ARQUIVO_BASE), "i").unwrap();
    let eventos = base.eventos(u64::MAX).unwrap();
    eventos
        .iter()
        .filter(|e| e.dono == HOST && e.chave == "carimbo")
        .map(|e| serde_json::from_slice::<Carimbo>(&e.valor).unwrap())
        .filter(|c| [NAO_VOLTOU, SEM_ATRIBUICAO].contains(&c.resultado.as_str()))
        .collect()
}

fn latente(i: &mut Instancia, encaixe: &str) -> bool {
    let posto: Posto = (None, encaixe.into());
    let placar = i.nucleo.placar().unwrap();
    placar.postos.get(&posto).is_some_and(|o| o.contadores.keys().any(|u| placar.latente(&posto, u)))
}

#[test]
fn quem_nao_volta_e_percebido_depois_de_reiniciar() {
    let (_temp, pasta) = instancia("some", Some(10));
    let mut i = abrir(&pasta);
    janela(&mut i, "abcde", "t");
    janela(&mut i, "abcde", "t");
    // Reinício no meio: as janelas vêm do log.
    drop(i);
    let mut i = abrir(&pasta);
    janela(&mut i, "fghij", "t");
    // O verificador aprova tudo com 1,0: não há como saber de quem descontar.
    let carimbos = atribuidos(&pasta);
    assert_eq!(carimbos.len(), 10);
    assert!(carimbos.iter().all(|c| c.resultado == SEM_ATRIBUICAO && c.ocupante.is_none()));
    assert!(!latente(&mut i, VERIFICAR));
    assert!(!latente(&mut i, TRATAR_ENTRADA));
    replay(Motor::novo().unwrap(), &pasta, u64::MAX).unwrap();
}

#[test]
fn quem_volta_nao_custa_nada() {
    let (_temp, pasta) = instancia("volta", Some(10));
    let mut i = abrir(&pasta);
    for _ in 0..4 {
        janela(&mut i, "abcde", "t");
    }
    // Um de cinco emissores novo é queda de exatamente 20%: não passa do limite.
    janela(&mut i, "abcdz", "t");
    assert!(atribuidos(&pasta).is_empty());
    assert!(!latente(&mut i, VERIFICAR));
}

#[test]
fn os_dois_niveis_contam() {
    // Os mesmos emissores pedindo outra coisa: nenhum dos dois níveis volta.
    let (_temp, pasta) = instancia("niveis", Some(10));
    let mut i = abrir(&pasta);
    janela(&mut i, "abcde", "t");
    janela(&mut i, "abcde", "t");
    janela(&mut i, "abcde", "outro");
    assert_eq!(atribuidos(&pasta).len(), 10);
    replay(Motor::novo().unwrap(), &pasta, u64::MAX).unwrap();
}

#[test]
fn janela_padrao_e_cem() {
    let (_temp, pasta) = instancia("padrao", None);
    let mut i = abrir(&pasta);
    for emissores in ["abcde", "abcde", "fghij"] {
        janela(&mut i, emissores, "t");
    }
    assert!(atribuidos(&pasta).is_empty());
}
