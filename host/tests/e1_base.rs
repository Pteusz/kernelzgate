mod comum;

use std::path::Path;

use kernelzgate::base::{Base, HOST};
use kernelzgate::instancia::{Instancia, ARQUIVO_BASE};
use kernelzgate::motor::Motor;
use kernelzgate::nucleo::{self, Carimbo, Entrada, Saida};
use kernelzgate::replay::replay;
use kernelzgate::unidade;

fn enviar(i: &mut Instancia, texto: &str) -> String {
    let e = Entrada { emissor: "t".into(), tipo: "t".into(), carga: texto.as_bytes().to_vec() };
    match i.entrada(&e).unwrap().1 {
        Saida::Ok(b) => String::from_utf8(b).unwrap(),
        outra => panic!("{outra:?}"),
    }
}

/// A mesma unidade com uma seção customizada a mais: outro arquivo, outro hash.
fn instalar_outra(pasta: &Path) -> Vec<u8> {
    let mut bytes = std::fs::read(comum::wasm("anotador")).unwrap();
    bytes.extend_from_slice(&[0, 3, 1, b'b', 1]);
    std::fs::write(pasta.join("unidades/anotador-b.wasm"), &bytes).unwrap();
    bytes
}

#[test]
fn base_e_so_insert() {
    let t = comum::Temp::nova("insert");
    let arquivo = t.0.join("b.sqlite");
    let base = Base::abrir(&arquivo, "x").unwrap();
    let a = base.inserir("dono", "k", b"1", 0).unwrap();
    let b = base.inserir("dono", "k", b"2", a.seq).unwrap();
    assert_eq!((a.seq, a.versao, a.origem), (1, 1, 1));
    assert_eq!((b.seq, b.lamport, b.versao, b.origem), (2, 2, 2, 1));
    assert_eq!(b.instancia, "x");
    assert_eq!(base.ler("dono", "k").unwrap().unwrap(), b"2");
    let db = rusqlite::Connection::open(&arquivo).unwrap();
    assert!(db.execute("UPDATE eventos SET valor=x'00'", []).is_err());
    assert!(db.execute("DELETE FROM eventos", []).is_err());
}

#[test]
fn unidade_b_nao_grava_em_chave_de_a() {
    let t = comum::Temp::nova("dono");
    let pasta = comum::instancia(&t, "i", &["anotador"]);
    let hash_a = unidade::hash(&std::fs::read(comum::wasm("anotador")).unwrap());
    let mut i = Instancia::abrir(Motor::novo().unwrap(), &pasta).unwrap();
    assert_eq!(enviar(&mut i, "g segredo de-A"), "v1");

    comum::remover(&pasta, "anotador");
    let hash_b = unidade::hash(&instalar_outra(&pasta));
    assert_ne!(hash_a, hash_b);
    assert_eq!(enviar(&mut i, "l segredo"), "nada");
    assert_eq!(enviar(&mut i, &format!("g {hash_a}/segredo invadido")), "fora-do-namespace");
    assert_eq!(enviar(&mut i, "g segredo de-B"), "v1");

    let base = Base::abrir(&pasta.join(ARQUIVO_BASE), "i").unwrap();
    assert_eq!(base.ler(&hash_a, "segredo").unwrap().unwrap(), b"de-A");
    assert_eq!(base.ler(&hash_b, "segredo").unwrap().unwrap(), b"de-B");
}

#[test]
fn replay_reconstroi_o_estado_identico() {
    let t = comum::Temp::nova("replay");
    let pasta = comum::instancia(&t, "i", &["anotador"]);
    let motor = Motor::novo().unwrap();
    let mut i = Instancia::abrir(motor.clone(), &pasta).unwrap();
    for texto in ["g a 1", "g a 2", "l a", "g b 3"] {
        enviar(&mut i, texto);
    }
    // Troca de unidade no meio: o replay usa a cópia por hash.
    comum::remover(&pasta, "anotador");
    comum::instalar(&pasta, "eco");
    enviar(&mut i, "oi");

    let r = replay(motor.clone(), &pasta, u64::MAX).unwrap();
    assert_eq!((r.entradas, r.nao_reexecutadas), (5, 0));
    let parcial = replay(motor.clone(), &pasta, 4).unwrap();
    assert_eq!(parcial.eventos, 4);

    let base = Base::abrir(&pasta.join(ARQUIVO_BASE), "i").unwrap();
    assert_eq!(r.eventos, base.eventos(u64::MAX).unwrap().len());
    let carimbo: Carimbo = serde_json::from_slice(&base.ler(HOST, "carimbo").unwrap().unwrap()).unwrap();
    assert_eq!(carimbo.resultado, "ok");
    assert!(carimbo.combustivel_usado > 0);
    assert_eq!(carimbo.encaixe, nucleo::TRATAR_ENTRADA);

    // Adultera a base descartável: o replay tem que perceber.
    let db = rusqlite::Connection::open(pasta.join(ARQUIVO_BASE)).unwrap();
    db.execute_batch("DROP TRIGGER so_insert_u; UPDATE eventos SET valor=x'39' WHERE chave='a' AND versao=2;")
        .unwrap();
    let erro = replay(motor, &pasta, u64::MAX).unwrap_err().to_string();
    assert!(erro.contains("replay diverge"), "{erro}");
}

#[test]
fn quebra_e_nao_ligado_sao_carimbados() {
    let t = comum::Temp::nova("quebra");
    let pasta = comum::instancia(&t, "i", &[]);
    let motor = Motor::novo().unwrap();
    let mut i = Instancia::abrir(motor.clone(), &pasta).unwrap();
    let e = Entrada { emissor: "t".into(), tipo: "t".into(), carga: vec![] };
    assert!(matches!(i.entrada(&e).unwrap().1, Saida::NaoLigado(_)));
    comum::instalar(&pasta, "trapa");
    assert_eq!(i.entrada(&e).unwrap().1, Saida::Quebra("trap".into()));
    replay(motor, &pasta, u64::MAX).unwrap();
}
