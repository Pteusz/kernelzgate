//! E10: `async func` na entrada, nos encaixes e nos efeitos.

mod comum;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use kernelzgate::base::{Base, HOST};
use kernelzgate::instancia::{Instancia, ARQUIVO_BASE};
use kernelzgate::membrana::{Efetuado, Resposta, ARQUIVO_EXTERNO};
use kernelzgate::motor::Motor;
use kernelzgate::nucleo::{Carimbo, Entrada, Saida, TRATAR_ENTRADA};
use kernelzgate::replay::replay;

struct Caso {
    _temp: comum::Temp,
    pasta: PathBuf,
    i: Instancia,
}

fn caso(nome: &str, unidades: &[&str]) -> Caso {
    let temp = comum::Temp::nova(nome);
    let pasta = comum::instancia(&temp, "i", unidades);
    let i = Instancia::abrir(Motor::novo().unwrap(), &pasta).unwrap();
    Caso { _temp: temp, pasta, i }
}

impl Caso {
    fn enviar(&mut self, carga: &str) -> Saida {
        let e = Entrada { emissor: "a".into(), tipo: "t".into(), carga: carga.into() };
        self.i.entrada(&e).unwrap().1
    }

    fn ok(&mut self, carga: &str) -> String {
        match self.enviar(carga) {
            Saida::Ok(b) => String::from_utf8(b).unwrap(),
            s => panic!("{carga}: {s:?}"),
        }
    }

    fn do_host<T: serde::de::DeserializeOwned>(&self, chave: &str) -> Vec<T> {
        let base = Base::abrir(&self.pasta.join(ARQUIVO_BASE), "i").unwrap();
        let eventos = base.eventos(u64::MAX).unwrap();
        eventos
            .iter()
            .filter(|e| e.dono == HOST && e.chave == chave)
            .map(|e| serde_json::from_slice(&e.valor).unwrap())
            .collect()
    }

    fn externo(&self) -> String {
        std::fs::read_to_string(self.pasta.join(ARQUIVO_EXTERNO)).unwrap_or_default()
    }

    fn conferir_replay(&self) {
        let antes = self.externo();
        replay(Motor::novo().unwrap(), &self.pasta, u64::MAX).unwrap();
        assert_eq!(self.externo(), antes, "o replay repetiu um efeito");
    }
}

#[test]
fn unidade_sincrona_ocupa_encaixe_declarado_assincrono() {
    let mut c = caso("sinc-em-assinc", &["entrada-assincrona", "dobrador"]);
    assert_eq!(c.ok("dobra 21"), "42");
    assert_eq!(c.ok("dois 1 2"), "2 4");
    let carimbos: Vec<Carimbo> = c.do_host("carimbo");
    assert_eq!(carimbos.iter().filter(|x| x.encaixe != TRATAR_ENTRADA && x.resultado == "ok").count(), 3);
    // O ocupante que quebra num encaixe `async` não é culpa de quem pediu.
    assert_eq!(c.enviar("dobra 13"), Saida::Quebra("dependencia".into()));
    let carimbos: Vec<Carimbo> = c.do_host("carimbo");
    let fim: Vec<&str> = carimbos[carimbos.len() - 2..].iter().map(|x| x.resultado.as_str()).collect();
    assert_eq!(fim, ["quebra:trap", "quebra:dependencia"]);
    c.conferir_replay();
}

#[test]
fn unidade_assincrona_ocupa_encaixe_assincrono_e_sincrono() {
    let mut c = caso("assinc-em-assinc", &["entrada-assincrona", "dobrador-lento"]);
    assert_eq!(c.ok("dobra 21"), "43");
    assert_eq!(c.ok("dois 1 2"), "3 5");
    c.conferir_replay();

    // Quem pede é síncrono; quem ocupa é `async` e espera de verdade.
    let mut c = caso("assinc-em-sinc", &["pede-dobro", "dobrador-lento"]);
    assert_eq!(c.ok("x"), "43");
    c.conferir_replay();
}

#[test]
fn efeito_assincrono_passa_pela_membrana_e_o_replay_reproduz() {
    let mut c = caso("efeito-assinc", &["entrada-assincrona", "dobrador"]);
    assert_eq!(c.ok("efeito registrar-externo n pagar"), "nao-ligado");
    comum::instalar(&c.pasta, "confirmador-lento");
    assert_eq!(c.ok("efeito registrar-externo n pagar"), "feito:");
    assert_eq!(c.ok("efeito registrar-externo n nao-pagar"), "recusado");
    let hora = c.ok("efeito relogio s x");
    assert!(hora.starts_with("feito:") && hora.len() > 15, "{hora}");
    assert_eq!(c.externo(), "pagar\n");
    let efeitos: Vec<Efetuado> = c.do_host("efeito");
    assert_eq!(efeitos.len(), 4);
    assert_eq!(Resposta::Feito(hora["feito:".len()..].into()), efeitos[3].resposta);
    c.conferir_replay();
}

#[test]
fn esperar_nao_gasta_combustivel_mas_conta_como_tempo() {
    let mut c = caso("espera", &["entrada-assincrona", "dobrador-lento"]);
    assert_eq!(c.ok("espera 1"), "esperou");
    assert_eq!(c.ok("espera 400"), "esperou");
    let gasto: Vec<u64> = c.do_host::<Carimbo>("carimbo").iter().map(|x| x.combustivel_usado).collect();
    assert!(gasto[0].abs_diff(gasto[1]) < 1_000, "{gasto:?}");

    let inicio = Instant::now();
    assert_eq!(c.enviar("espera 8000"), Saida::Quebra("tempo".into()));
    assert!(inicio.elapsed() < Duration::from_secs(5), "{:?}", inicio.elapsed());
    // A espera dentro do ocupante conta igual. Quem estoura primeiro depende de
    // milissegundos: o ocupante (e quem pediu leva `dependencia`) ou quem pediu.
    let antes = c.do_host::<Carimbo>("carimbo").len();
    let saida = c.enviar("dobra 999");
    assert!(matches!(&saida, Saida::Quebra(m) if m == "tempo" || m == "dependencia"), "{saida:?}");
    let carimbos: Vec<Carimbo> = c.do_host("carimbo");
    assert!(carimbos[antes..].iter().any(|x| x.resultado == "quebra:tempo"));
    c.conferir_replay();
}
