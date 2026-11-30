//! `GET /saude`, o retorno do deploy e o serviço do usuário. O deploy roda de
//! verdade, com `local` como destino, numa pasta e numa porta descartáveis.

mod comum;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use kernelzgate::instancia::ARQUIVO_CONFIG;

use comum::host::{binario, Host};

#[test]
fn saude_lista_as_instancias_abertas() {
    let t = comum::Temp::nova("saude");
    let a = comum::instancia(&t, "a", &["eco"]);
    let b = comum::instancia(&t, "b", &["eco"]);
    std::fs::write(b.join(ARQUIVO_CONFIG), "isto não é json").unwrap();
    let host = Host::subir(&[&a, &b]);
    assert_eq!(host.pedir("GET", "/saude", b""), (200, r#"{"instancias":["a"]}"#.to_string()));

    std::fs::remove_file(b.join(ARQUIVO_CONFIG)).unwrap();
    assert_eq!(host.entrada("b", "x").0, 200);
    assert_eq!(host.pedir("GET", "/saude", b""), (200, r#"{"instancias":["a","b"]}"#.to_string()));
    assert_eq!(host.pedir("POST", "/saude", b"").0, 404);
}

/// `None` se ninguém atende na porta.
fn saude(porta: u16) -> Option<String> {
    let mut s = TcpStream::connect(("127.0.0.1", porta)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    s.write_all(b"GET /saude HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").ok()?;
    let mut r = String::new();
    s.read_to_string(&mut r).ok()?;
    r.starts_with("HTTP/1.1 200").then(|| r.split_once("\r\n\r\n").unwrap().1.to_string())
}

fn esperar_saude(porta: u16) -> String {
    let inicio = Instant::now();
    loop {
        if let Some(corpo) = saude(porta) {
            return corpo;
        }
        assert!(inicio.elapsed() < Duration::from_secs(30), "o host não voltou");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Um `dist/` com o binário dado.
fn dist(raiz: &Path, nome: &str, binario: &[u8]) -> PathBuf {
    let d = raiz.join(nome);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("kernelzgate"), binario).unwrap();
    std::fs::set_permissions(d.join("kernelzgate"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let soma = Command::new("sha256sum").arg("kernelzgate").current_dir(&d).output().unwrap();
    std::fs::write(d.join("kernelzgate.sha256"), soma.stdout).unwrap();
    d
}

fn bom(raiz: &Path) -> PathBuf {
    dist(raiz, "bom", &std::fs::read(binario()).unwrap())
}

/// Pasta e porta de um deploy; derruba o que sobrar quando o teste termina.
struct Destino {
    pasta: PathBuf,
    porta: u16,
    _temp: comum::Temp,
}

impl Destino {
    fn novo(nome: &str) -> Destino {
        let temp = comum::Temp::nova(nome);
        let porta = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
        Destino { pasta: temp.0.join("alvo"), porta, _temp: temp }
    }

    fn raiz(&self) -> &Path {
        &self._temp.0
    }

    fn deploy(&self, dist: &Path, extra: &[&str]) -> Output {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/deploy.sh");
        Command::new("bash")
            .arg(script)
            .arg("local")
            .arg(&self.pasta)
            .arg(self.porta.to_string())
            .args(extra)
            .env("KERNELZGATE_DIST", dist)
            .output()
            .unwrap()
    }

    fn versao_ativa(&self) -> PathBuf {
        std::fs::read_link(self.pasta.join("kernelzgate")).unwrap()
    }

    fn unidade(&self) -> String {
        format!("kernelzgate-{}.service", self.porta)
    }

    fn arquivo_unidade(&self) -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap()).join(".config/systemd/user").join(self.unidade())
    }
}

impl Drop for Destino {
    fn drop(&mut self) {
        if self.arquivo_unidade().exists() {
            systemctl(&["disable", "--now", &self.unidade()]);
            let _ = std::fs::remove_file(self.arquivo_unidade());
            systemctl(&["daemon-reload"]);
        }
        if let Ok(pid) = std::fs::read_to_string(self.pasta.join("pid")) {
            let _ = Command::new("kill").arg(pid.trim()).status();
        }
    }
}

fn systemctl(args: &[&str]) -> bool {
    let mut c = Command::new("systemctl");
    if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
        let uid = Command::new("id").arg("-u").output().unwrap();
        c.env("XDG_RUNTIME_DIR", format!("/run/user/{}", String::from_utf8_lossy(&uid.stdout).trim()));
    }
    c.arg("--user").args(args).status().unwrap().success()
}

fn texto(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

const ABERTA: &str = r#"{"instancias":["principal"]}"#;

/// Binário que sai na inicialização.
const SAI: &[u8] = b"#!/bin/sh\necho defeito proposital >&2\nexit 1\n";

#[test]
fn deploy_defeituoso_volta_a_versao_anterior() {
    let d = Destino::novo("retorno");
    let o = d.deploy(&bom(d.raiz()), &[]);
    assert!(o.status.success(), "{}", texto(&o));
    assert_eq!(saude(d.porta).as_deref(), Some(ABERTA));
    let boa = d.versao_ativa();

    let o = d.deploy(&dist(d.raiz(), "sai", SAI), &[]);
    assert!(!o.status.success(), "{}", texto(&o));
    assert!(texto(&o).contains("a versão anterior voltou"), "{}", texto(&o));
    assert_eq!(saude(d.porta).as_deref(), Some(ABERTA));
    assert_eq!(d.versao_ativa(), boa);
    assert!(boa.exists());
}

#[test]
fn deploy_que_nao_responde_em_30s_volta_a_versao_anterior() {
    let d = Destino::novo("mudo");
    assert!(d.deploy(&bom(d.raiz()), &[]).status.success());
    let boa = d.versao_ativa();

    let inicio = Instant::now();
    let o = d.deploy(&dist(d.raiz(), "mudo", b"#!/bin/sh\nexec sleep 120\n"), &[]);
    assert!(!o.status.success(), "{}", texto(&o));
    assert!(inicio.elapsed() >= Duration::from_secs(29), "{:?}", inicio.elapsed());
    assert!(inicio.elapsed() < Duration::from_secs(60), "{:?}", inicio.elapsed());
    assert_eq!(saude(d.porta).as_deref(), Some(ABERTA));
    assert_eq!(d.versao_ativa(), boa);
}

#[test]
fn primeira_instalacao_defeituosa_nao_deixa_nada() {
    let d = Destino::novo("primeira");
    let o = d.deploy(&dist(d.raiz(), "sai", SAI), &[]);
    assert!(!o.status.success(), "{}", texto(&o));
    assert!(texto(&o).contains("nada ficou no ar"), "{}", texto(&o));
    assert!(saude(d.porta).is_none());
    assert!(std::fs::read_link(d.pasta.join("kernelzgate")).is_err());
}

/// Precisa de systemd de usuário: cria e remove uma unidade de verdade.
#[test]
fn servico_volta_depois_de_restart_e_tambem_retorna() {
    let d = Destino::novo("servico");
    let o = d.deploy(&bom(d.raiz()), &["--servico"]);
    assert!(o.status.success(), "{}", texto(&o));
    assert_eq!(saude(d.porta).as_deref(), Some(ABERTA));
    assert!(systemctl(&["is-enabled", "--quiet", &d.unidade()]), "não sobe no boot");
    assert!(!d.pasta.join("pid").exists());

    assert!(systemctl(&["restart", &d.unidade()]));
    assert_eq!(esperar_saude(d.porta), ABERTA);

    // Sem repetir `--servico`: o deploy continua passando pelo serviço.
    let boa = d.versao_ativa();
    let o = d.deploy(&dist(d.raiz(), "sai", SAI), &[]);
    assert!(!o.status.success(), "{}", texto(&o));
    assert_eq!(saude(d.porta).as_deref(), Some(ABERTA));
    assert_eq!(d.versao_ativa(), boa);
    assert!(systemctl(&["is-active", "--quiet", &d.unidade()]));

    assert!(systemctl(&["restart", &d.unidade()]));
    assert_eq!(esperar_saude(d.porta), ABERTA);
}
