mod comum;

use std::path::{Path, PathBuf};

use kernelzgate::base::{Base, HOST};
use kernelzgate::instancia::{Instancia, ARQUIVO_BASE};
use kernelzgate::juiz::{CONFIRMAR, VERIFICAR};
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

    fn externo(&self) -> String {
        std::fs::read_to_string(self.pasta.join(ARQUIVO_EXTERNO)).unwrap_or_default()
    }

    /// O replay reconstrói o mesmo log sem tocar o mundo de fora.
    fn conferir_replay(&self) {
        let antes = self.externo();
        replay(Motor::novo().unwrap(), &self.pasta, u64::MAX).unwrap();
        assert_eq!(self.externo(), antes, "o replay repetiu um efeito");
    }
}

fn do_host<T: serde::de::DeserializeOwned>(pasta: &Path, chave: &str) -> Vec<T> {
    let base = Base::abrir(&pasta.join(ARQUIVO_BASE), "i").unwrap();
    let eventos = base.eventos(u64::MAX).unwrap();
    eventos
        .iter()
        .filter(|e| e.dono == HOST && e.chave == chave)
        .map(|e| serde_json::from_slice(&e.valor).unwrap())
        .collect()
}

fn carimbos(pasta: &Path, encaixe: &str) -> Vec<Carimbo> {
    do_host::<Carimbo>(pasta, "carimbo").into_iter().filter(|c| c.encaixe == encaixe).collect()
}

#[test]
fn irreversivel_sem_confirmador_nao_acontece() {
    let mut c = caso("sem-confirmador", &["pede-efeito"]);
    assert_eq!(c.ok("registrar-externo n pagar"), "nao-ligado");
    // Declarar-se reversível não muda a classe.
    assert_eq!(c.ok("registrar-externo s pagar"), "nao-ligado");
    // Mas a unidade pode tornar mais estrito um reversível.
    assert_eq!(c.ok("relogio n x"), "nao-ligado");
    assert_eq!(c.ok("apagar-tudo s x"), "recusado");
    assert_eq!(c.externo(), "");
    assert!(!c.pasta.join(ARQUIVO_EXTERNO).exists());
    assert!(carimbos(&c.pasta, CONFIRMAR).iter().all(|x| x.resultado == "nao-ligado"));
    c.conferir_replay();
    assert!(!c.pasta.join(ARQUIVO_EXTERNO).exists());
}

#[test]
fn relogio_passa_direto_e_o_replay_devolve_a_mesma_hora() {
    let mut c = caso("relogio", &["pede-efeito"]);
    let resposta = c.ok("relogio s x");
    let ms: u128 = resposta.strip_prefix("feito:").unwrap().parse().unwrap();
    assert!(ms > 1_700_000_000_000);
    assert!(carimbos(&c.pasta, CONFIRMAR).is_empty());
    let gravados: Vec<Efetuado> = do_host(&c.pasta, "efeito");
    assert_eq!(gravados[0].resposta, Resposta::Feito(ms.to_string().into_bytes()));
    std::thread::sleep(std::time::Duration::from_millis(5));
    c.conferir_replay();
}

#[test]
fn com_confirmador_o_efeito_acontece_uma_vez() {
    let mut c = caso("confirmador", &["pede-efeito", "confirmador-sim"]);
    assert_eq!(c.ok("registrar-externo n pagar 10"), "feito:");
    assert_eq!(c.externo(), "pagar 10\n");
    assert_eq!(c.ok("registrar-externo n nao pagar"), "recusado");
    // O confirmador não consegue pedir efeito próprio.
    assert_eq!(c.ok("registrar-externo n juiz"), "feito:");
    assert_eq!(c.externo(), "pagar 10\njuiz\n");
    c.conferir_replay();

    // Confirmador quebrado é um não; sem confirmador, o encaixe fica vazio.
    assert_eq!(c.ok("registrar-externo n trapa"), "recusado");
    assert_eq!(c.ok("registrar-externo n trapa"), "recusado");
    comum::remover(&c.pasta, "confirmador-sim");
    assert_eq!(c.ok("registrar-externo n depois"), "nao-ligado");
    assert_eq!(c.externo(), "pagar 10\njuiz\n");
    c.conferir_replay();
}

#[test]
fn verificador_da_folga_ou_quebra() {
    let mut c = caso("verificador", &["eco"]);
    assert_eq!(c.ok("ruim"), "ruim");
    assert_eq!(carimbos(&c.pasta, TRATAR_ENTRADA)[0].folga, 1.0);

    comum::instalar(&c.pasta, "verificador-rigido");
    assert_eq!(c.ok(""), "");
    assert_eq!(carimbos(&c.pasta, TRATAR_ENTRADA)[1].folga, 0.5);
    assert_eq!(c.enviar("ruim"), Saida::Quebra("verificador: reprovada".into()));
    assert_eq!(carimbos(&c.pasta, TRATAR_ENTRADA)[2].resultado, "quebra:verificador: reprovada");
    // Verificador que quebra não reprova a unidade e perde o próprio posto.
    assert_eq!(c.ok("trapa"), "trapa");
    assert_eq!(c.ok("trapa"), "trapa");
    let dele = carimbos(&c.pasta, VERIFICAR);
    assert_eq!(dele.iter().filter(|x| x.resultado == "quebra:trap").count(), 2);
    c.conferir_replay();
}

#[test]
fn reprovada_pelo_verificador_perde_o_posto() {
    let mut c = caso("reprovada", &["eco", "verificador-rigido"]);
    assert!(matches!(c.enviar("ruim"), Saida::Quebra(_)));
    assert!(matches!(c.enviar("ruim"), Saida::Quebra(_)));
    // Latente e sem outra: é tentada, e acertando sai da faixa.
    assert_eq!(c.ok("bom"), "bom");
    c.conferir_replay();
}

#[test]
fn verificador_julga_encaixe_entre_unidades() {
    let mut c = caso("verifica-interno", &["c3-pede", "c3-igual", "verificador-rigido"]);
    assert_eq!(c.enviar("x"), Saida::Quebra("dependencia".into()));
    let slot: Vec<Carimbo> = do_host::<Carimbo>(&c.pasta, "carimbo")
        .into_iter()
        .filter(|x| x.consumidor.is_some())
        .collect();
    assert_eq!(slot.len(), 1);
    assert_eq!((slot[0].resultado.as_str(), slot[0].folga), ("quebra:verificador: reprovada", 0.0));
    c.conferir_replay();
}
