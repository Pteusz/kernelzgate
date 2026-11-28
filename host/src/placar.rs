//! Quem ocupa cada posto e com que contador. Tudo derivado dos carimbos: nada
//! daqui é gravado.

use std::collections::BTreeMap;

use anyhow::Result;

use crate::base::{Base, HOST};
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
    /// Por unidade.
    pub contadores: BTreeMap<String, f64>,
}

#[derive(Debug, Default)]
pub struct Placar {
    lido_ate: u64,
    pub postos: BTreeMap<Posto, Ocupacao>,
}

impl Placar {
    /// Lê os carimbos que ainda não viu.
    pub fn atualizar(&mut self, base: &Base) -> Result<()> {
        for e in base.desde(self.lido_ate)? {
            if e.dono == HOST && e.chave == "carimbo" {
                self.contar(&serde_json::from_slice(&e.valor)?);
            }
            self.lido_ate = e.seq;
        }
        Ok(())
    }

    fn contar(&mut self, c: &Carimbo) {
        let Some(unidade) = &c.ocupante else { return };
        let posto = self.postos.entry((c.consumidor.clone(), c.encaixe.clone())).or_default();
        // Atribuição por recorrência não é passagem: não muda quem é titular.
        if c.resultado != NAO_VOLTOU {
            posto.titular = Some(unidade.clone());
        }
        let passo = match c.resultado.as_str() {
            "ok" => 1.0,
            // A quebra foi de quem esta unidade chamou.
            "quebra:dependencia" => return,
            r if r.starts_with("quebra:") => -1.0,
            _ => return,
        };
        let contador = posto.contadores.entry(unidade.clone()).or_insert(0.0);
        *contador += ALFA * (passo - *contador);
    }

    pub fn contador(&self, posto: &Posto, unidade: &str) -> f64 {
        self.postos.get(posto).and_then(|o| o.contadores.get(unidade)).copied().unwrap_or(0.0)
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
