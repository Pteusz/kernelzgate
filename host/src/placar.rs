//! Quem ocupa cada posto e com que contador. Tudo derivado dos carimbos e do
//! conjunto de unidades no log: nada daqui é gravado.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use anyhow::Result;

use crate::base::{Base, HOST};
use crate::juiz::{CONFIRMAR, VERIFICAR};
use crate::nucleo::Carimbo;

/// Peso da passagem nova na média móvel.
pub const ALFA: f64 = 0.3;
/// Abaixo disso a unidade fica latente naquele posto.
pub const LIMIAR: f64 = -0.5;
/// Carimbo de quem respondeu a uma entrada que não voltou.
pub const NAO_VOLTOU: &str = "quebra:nao-voltou";
/// Entrada que não voltou sem nada que diga de quem descontar.
pub const SEM_ATRIBUICAO: &str = "desconhecido:atribuicao";

/// (quem pede — `None` é o host —, encaixe).
pub type Posto = (Option<String>, String);

#[derive(Debug, Default)]
pub struct Ocupacao {
    /// Último ocupante carimbado.
    pub titular: Option<String>,
    /// Por unidade. Valor acumulado; o que vale na escolha é `Placar::contador`.
    pub contadores: BTreeMap<String, f64>,
    contextos: BTreeMap<String, Contexto>,
}

/// Como estava o posto na última passagem contada de uma unidade.
#[derive(Debug)]
struct Contexto {
    verificador: Option<String>,
    conjunto: Arc<BTreeSet<String>>,
}

impl Contexto {
    /// O verificador `agora` é outro? Sem nenhum visto na época, só conta o que
    /// ainda não estava instalado.
    fn mudou(&self, agora: Option<&str>) -> bool {
        match &self.verificador {
            Some(antes) => agora != Some(antes.as_str()),
            None => agora.is_some_and(|v| !self.conjunto.contains(v)),
        }
    }
}

/// Os próprios juízes não têm quem os julgue.
fn julgado(posto: &Posto) -> bool {
    posto.0.is_some() || (posto.1 != VERIFICAR && posto.1 != CONFIRMAR)
}

#[derive(Debug, Default)]
pub struct Placar {
    lido_ate: u64,
    pub postos: BTreeMap<Posto, Ocupacao>,
    /// Último verificador que julgou e continua instalado e fora de latência.
    verificador: Option<String>,
    conjunto: Arc<BTreeSet<String>>,
    /// Verificador que julga agora. `None` por fora = ainda não resolvido.
    pub julgando: Option<Option<String>>,
}

impl Placar {
    /// Lê os carimbos que ainda não viu.
    pub fn atualizar(&mut self, base: &Base) -> Result<()> {
        for e in base.desde(self.lido_ate)? {
            if e.dono == HOST && e.chave == "carimbo" {
                self.contar(&serde_json::from_slice(&e.valor)?);
            } else if e.dono == HOST && e.chave == "unidades" {
                self.conjunto = Arc::new(serde_json::from_slice(&e.valor)?);
                self.verificador = self.verificador.take().filter(|v| self.conjunto.contains(v));
            }
            self.lido_ate = e.seq;
        }
        Ok(())
    }

    fn contar(&mut self, c: &Carimbo) {
        let Some(unidade) = &c.ocupante else { return };
        let chave: Posto = (c.consumidor.clone(), c.encaixe.clone());
        let do_verificador = c.consumidor.is_none() && c.encaixe == VERIFICAR;
        if do_verificador {
            self.verificador = Some(unidade.clone());
        }
        let passo = match c.resultado.as_str() {
            "ok" => Some(1.0),
            // A quebra foi de quem esta unidade chamou.
            "quebra:dependencia" => None,
            r if r.starts_with("quebra:") => Some(-1.0),
            _ => return,
        };
        let posto = self.postos.entry(chave.clone()).or_default();
        if let Some(passo) = passo {
            // Sem verificador visto agora, o antigo só mudou se saiu do conjunto.
            let mudou = posto.contextos.get(unidade).is_some_and(|x| match (&x.verificador, &self.verificador) {
                (Some(antes), None) => !self.conjunto.contains(antes),
                (_, agora) => x.mudou(agora.as_deref()),
            });
            let contador = posto.contadores.entry(unidade.clone()).or_insert(0.0);
            if *contador < LIMIAR && mudou && julgado(&chave) {
                *contador = 0.0;
            }
            *contador += ALFA * (passo - *contador);
            let contexto = Contexto { verificador: self.verificador.clone(), conjunto: self.conjunto.clone() };
            posto.contextos.insert(unidade.clone(), contexto);
        }
        // Latente não é titular; volta a ser quando sai da faixa.
        if posto.contadores.get(unidade).is_some_and(|v| *v < LIMIAR) {
            if posto.titular.as_ref() == Some(unidade) {
                posto.titular = None;
            }
            if do_verificador {
                self.verificador = None;
            }
        } else if c.resultado != NAO_VOLTOU {
            // Atribuição por recorrência não é passagem: não muda quem é titular.
            posto.titular = Some(unidade.clone());
        }
    }

    /// Contador que vale agora: uma latente recomeça em 0 se o verificador do
    /// posto mudou desde a última passagem dela.
    pub fn contador(&self, posto: &Posto, unidade: &str) -> f64 {
        let Some(o) = self.postos.get(posto) else { return 0.0 };
        let c = o.contadores.get(unidade).copied().unwrap_or(0.0);
        let recomeca = c < LIMIAR
            && julgado(posto)
            && self.julgando.as_ref().is_some_and(|agora| {
                o.contextos.get(unidade).is_some_and(|x| x.mudou(agora.as_deref()))
            });
        if recomeca {
            0.0
        } else {
            c
        }
    }

    pub fn latente(&self, posto: &Posto, unidade: &str) -> bool {
        self.contador(posto, unidade) < LIMIAR
    }

    pub fn titular(&self, posto: &Posto, unidade: &str) -> bool {
        self.postos.get(posto).is_some_and(|o| o.titular.as_deref() == Some(unidade))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn carimbo(resultado: &str) -> Carimbo {
        Carimbo {
            encaixe: "e".into(),
            consumidor: None,
            ocupante: Some("u".into()),
            combustivel_usado: 0,
            folga: 1.0,
            resultado: resultado.into(),
        }
    }

    #[test]
    fn media_movel_e_limiar() {
        let posto: Posto = (None, "e".into());
        let mut p = Placar::default();
        p.contar(&carimbo("quebra:trap"));
        assert!(!p.latente(&posto, "u"));
        p.contar(&carimbo("quebra:dependencia"));
        assert!((p.contador(&posto, "u") + 0.3).abs() < 1e-12);
        p.contar(&carimbo("quebra:trap"));
        assert!(p.latente(&posto, "u"));
        // Com histórico bom, são precisas quatro quebras seguidas.
        let mut p = Placar::default();
        (0..50).for_each(|_| p.contar(&carimbo("ok")));
        for n in 1..=4 {
            p.contar(&carimbo("quebra:tempo"));
            assert_eq!(p.latente(&posto, "u"), n == 4, "quebra {n}");
        }
        assert!(!p.latente(&(Some("outro".into()), "e".into()), "u"), "só naquele posto");
    }
}
