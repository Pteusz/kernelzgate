mod comum;

use std::path::Path;
use std::process::Command;

use kernelzgate::motor::Motor;
use kernelzgate::replay::replay;

use comum::host::{binario, Host};

fn estado(pasta: &Path) -> String {
    let s = Command::new(binario()).arg("estado").arg(pasta).output().unwrap();
    assert!(s.status.success(), "{}", String::from_utf8_lossy(&s.stderr));
    String::from_utf8(s.stdout).unwrap()
}

#[test]
fn rotas_e_codigos() {
    let t = comum::Temp::nova("rotas");
    let pasta = comum::instancia(&t, "loja", &[]);
    let host = Host::subir(&[&pasta]);
    assert_eq!(host.entrada("loja", "oi").0, 503);
    assert_eq!(host.entrada("outra", "oi").0, 404);
    assert_eq!(host.pedir("GET", "/entrada/loja", b"").0, 404);
    assert_eq!(host.pedir("POST", "/", b"").0, 404);
    assert_eq!(host.entrada("loja", &"x".repeat(300 << 10)).0, 413);
    // Entra uma unidade com o host no ar.
    comum::instalar(&pasta, "eco");
    assert_eq!(host.entrada("loja", "oi"), (200, "oi".to_string()));
}

#[test]
fn quem_trapa_e_substituido_sem_reiniciar_o_host() {
    let t = comum::Temp::nova("degrada");
    let pasta = comum::instancia(&t, "i", &["trapa"]);
    let host = Host::subir(&[&pasta]);
    assert_eq!(host.entrada("i", "1"), (502, "quebra:trap".to_string()));
    // A candidata nova não tira o posto antes de a titular degradar.
    comum::instalar(&pasta, "eco");
    assert_eq!(host.entrada("i", "2").0, 502);
    assert_eq!(host.entrada("i", "3"), (200, "3".to_string()));
    assert_eq!(host.entrada("i", "4"), (200, "4".to_string()));
    let e = estado(&pasta);
    assert!(e.contains("contador -0.510 (latente)"), "{e}");
    assert!(e.contains("(titular)"), "{e}");

    // O contador vem do log: sobrevive ao reinício.
    drop(host);
    let host = Host::subir(&[&pasta]);
    assert_eq!(host.entrada("i", "5"), (200, "5".to_string()));
    // Sem a outra, a degradada não volta; o motivo fica visível.
    comum::remover(&pasta, "eco");
    let (status, motivo) = host.entrada("i", "6");
    assert_eq!(status, 503);
    assert!(motivo.contains("degradadas"), "{motivo}");
    drop(host);
    replay(Motor::novo().unwrap(), &pasta, u64::MAX).unwrap();
}

#[test]
fn degrada_tambem_num_encaixe_entre_unidades() {
    let t = comum::Temp::nova("degrada-interno");
    let pasta = comum::instancia(&t, "i", &["c3-pede", "c3-quebra"]);
    let host = Host::subir(&[&pasta]);
    assert_eq!(host.entrada("i", "1"), (502, "quebra:dependencia".to_string()));
    comum::instalar(&pasta, "c3-igual");
    assert_eq!(host.entrada("i", "2").0, 502);
    // Quem chamou não perdeu contador; só o ocupante quebrado saiu.
    assert_eq!(host.entrada("i", "3"), (200, "11 12 13 14".to_string()));
    drop(host);
    replay(Motor::novo().unwrap(), &pasta, u64::MAX).unwrap();
}
