//! Duas instâncias no mesmo processo do binário.

mod comum;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

use kernelzgate::base::Base;
use kernelzgate::instancia::{ARQUIVO_BASE, ARQUIVO_CONFIG};
use kernelzgate::motor::Motor;
use kernelzgate::replay::replay;

use comum::host::Host;

fn contem(onde: &[u8], o_que: &[u8]) -> bool {
    onde.windows(o_que.len()).any(|j| j == o_que)
}

#[test]
fn atualizar_uma_instancia_nao_depende_da_outra() {
    let t = comum::Temp::nova("multi");
    let a = comum::instancia(&t, "a", &["eco"]);
    let b = comum::instancia(&t, "b", &["trapa"]);
    // `b` nem abre.
    std::fs::write(b.join(ARQUIVO_CONFIG), "isto não é json").unwrap();
    let host = Host::subir(&[&a, &b]);
    assert_eq!(host.entrada("a", "segredo-de-a"), (200, "segredo-de-a".to_string()));
    assert_eq!(host.entrada("b", "x").0, 500);

    // Atualiza `a` com `b` quebrada.
    comum::remover(&a, "eco");
    assert_eq!(host.entrada("a", "x").0, 503);
    comum::instalar(&a, "eco");

    // Conserta `b` sem reiniciar; a unidade dela quebra e degrada só lá.
    std::fs::remove_file(b.join(ARQUIVO_CONFIG)).unwrap();
    assert_eq!(host.entrada("b", "1").0, 502);
    assert_eq!(host.entrada("b", "2").0, 502);
    // Latente e sozinha: continua sendo tentada.
    assert_eq!(host.entrada("b", "3").0, 502);
    // A mesma unidade em `a` começa do zero.
    comum::remover(&a, "eco");
    comum::instalar(&a, "trapa");
    assert_eq!(host.entrada("a", "x"), (502, "quebra:trap".to_string()));
    comum::instalar(&b, "eco");
    assert_eq!(host.entrada("b", "4"), (200, "4".to_string()));
    drop(host);

    // O que entrou em `a` está na base de `a` e não na de `b`. A base guarda a
    // entrada em JSON: a carga é uma lista de números.
    let marca = serde_json::to_vec(&b"segredo-de-a".to_vec()).unwrap();
    let tem = |pasta: &Path, nome: &str| {
        let base = Base::abrir(&pasta.join(ARQUIVO_BASE), nome).unwrap();
        base.eventos(u64::MAX).unwrap().iter().any(|e| contem(&e.valor, &marca))
    };
    assert!(tem(&a, "a"));
    assert!(!tem(&b, "b"));
    for pasta in [&a, &b] {
        replay(Motor::novo().unwrap(), pasta, u64::MAX).unwrap();
    }
}

#[test]
fn uma_instancia_presa_nao_segura_a_outra() {
    let t = comum::Temp::nova("presa");
    let a = comum::instancia(&t, "a", &["eco"]);
    let b = comum::instancia(&t, "b", &["eco"]);
    let host = Host::subir(&[&a, &b]);
    // Um corpo que nunca termina de chegar prende a fila de `b`.
    let mut lento = TcpStream::connect(("127.0.0.1", host.porta)).unwrap();
    lento.write_all(b"POST /entrada/b HTTP/1.1\r\nHost: x\r\nContent-Length: 5000\r\n\r\ncomeco").unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(host.entrada("a", "oi"), (200, "oi".to_string()));
    lento.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    assert!(lento.read(&mut [0; 1]).is_err(), "o pedido lento ainda devia estar preso");
}
