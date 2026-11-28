//! O binário de verdade, numa porta livre.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// `KERNELZGATE_BIN` aponta o artefato a testar (scripts/release.sh).
pub fn binario() -> PathBuf {
    std::env::var_os("KERNELZGATE_BIN").map_or_else(|| env!("CARGO_BIN_EXE_kernelzgate").into(), PathBuf::from)
}

/// Morre com o teste.
pub struct Host {
    processo: Child,
    pub porta: u16,
}

impl Host {
    pub fn subir(instancias: &[&Path]) -> Host {
        let mut processo = Command::new(binario())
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

    pub fn pedir(&self, metodo: &str, caminho: &str, corpo: &[u8]) -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", self.porta)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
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

    pub fn entrada(&self, instancia: &str, corpo: &str) -> (u16, String) {
        self.pedir("POST", &format!("/entrada/{instancia}"), corpo.as_bytes())
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.processo.kill();
        let _ = self.processo.wait();
    }
}
