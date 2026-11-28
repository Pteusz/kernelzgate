mod comum;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use kernelzgate::motor::Motor;
use kernelzgate::replay::replay;

/// O binário de verdade, numa porta livre. Morre com o teste.
struct Host {
    processo: Child,
    porta: u16,
}

impl Host {
    fn subir(instancias: &[&Path]) -> Host {
        let mut processo = Command::new(env!("CARGO_BIN_EXE_kernelzgate"))
            .arg("servir")
            .args(instancias)
            .args(["--porta", "0"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut linha = String::new();
        BufReader::new(processo.stdout.take().unwrap()).read_line(&mut linha).unwrap();
        let porta = linha.trim().rsplit(':').next().unwrap().parse().unwrap();
        Host { processo, porta }
    }

    fn pedir(&self, metodo: &str, caminho: &str, corpo: &[u8]) -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", self.porta)).unwrap();
        let cabeca = format!(
            "{metodo} {caminho} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            corpo.len()
        );
        s.write_all(cabeca.as_bytes()).unwrap();
        // O servidor pode recusar antes de ler tudo.
        let _ = s.write_all(corpo);
        let mut r = String::new();
        let _ = s.read_to_string(&mut r);
        let status = r.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, r.split_once("\r\n\r\n").map_or(String::new(), |p| p.1.to_string()))
    }

    fn entrada(&self, instancia: &str, corpo: &str) -> (u16, String) {
        self.pedir("POST", &format!("/entrada/{instancia}"), corpo.as_bytes())
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.processo.kill();
        let _ = self.processo.wait();
    }
}

fn estado(pasta: &Path) -> String {
    let s = Command::new(env!("CARGO_BIN_EXE_kernelzgate")).arg("estado").arg(pasta).output().unwrap();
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
