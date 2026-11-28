//! Fim genérico: quem volta. Assinaturas de cada entrada, em janelas, tiradas
//! do log; quando a recorrência cai, diz quem respondeu ao que não voltou.

use std::collections::{BTreeSet, HashSet};

use anyhow::Result;

use crate::base::{Base, HOST};
use crate::nucleo::{Carimbo, Entrada, TRATAR_ENTRADA};
use crate::placar::Posto;
use crate::primitivo::{identidade_no_nivel, Grafo, No};

pub const JANELA_PADRAO: usize = 100;
/// A recorrência precisa cair mais que esta fração da anterior.
pub const QUEDA: f64 = 0.2;

/// Nível 0: mesmo tipo de pedido e mesmo emissor. Nível 1: mesmo tipo de pedido.
const NIVEIS: [u8; 2] = [0, 1];

type Assinatura = [u8; 32];

struct Passada {
    seq: u64,
    assinaturas: [Assinatura; 2],
    ocupantes: BTreeSet<(Posto, String)>,
    respondida: bool,
}

pub struct Recorrencia {
    lido_ate: u64,
    janela: usize,
    anterior: Vec<Passada>,
    atual: Vec<Passada>,
    /// Recorrência com que a janela anterior fechou, por nível.
    taxa: Option<[f64; 2]>,
}

impl Default for Recorrencia {
    fn default() -> Recorrencia {
        Recorrencia { lido_ate: 0, janela: JANELA_PADRAO, anterior: Vec::new(), atual: Vec::new(), taxa: None }
    }
}

fn assinar(e: &Entrada) -> [Assinatura; 2] {
    let no = No { tipo: e.tipo.clone(), valor: Some(e.emissor.clone()) };
    let grafo = Grafo::novo(vec![("pedido".into(), no)], Vec::new());
    NIVEIS.map(|n| identidade_no_nivel(&grafo, n))
}

impl Recorrencia {
    /// Lê o que ainda não viu.
    pub fn atualizar(&mut self, base: &Base) -> Result<()> {
        for e in base.desde(self.lido_ate)? {
            self.lido_ate = e.seq;
            if e.dono != HOST {
                continue;
            }
            match e.chave.as_str() {
                // Janela de outro tamanho não se compara: recomeça.
                "janela" => {
                    *self = Recorrencia { lido_ate: e.seq, janela: serde_json::from_slice(&e.valor)?, ..Default::default() }
                }
                "entrada" => {
                    if self.atual.len() >= self.janela {
                        self.taxa = self.taxas();
                        self.anterior = std::mem::take(&mut self.atual);
                    }
                    self.atual.push(Passada {
                        seq: e.seq,
                        assinaturas: assinar(&serde_json::from_slice(&e.valor)?),
                        ocupantes: BTreeSet::new(),
                        respondida: false,
                    });
                }
                "carimbo" => {
                    let c: Carimbo = serde_json::from_slice(&e.valor)?;
                    let Some(passada) = self.atual.last_mut().filter(|p| p.seq == e.origem) else { continue };
                    let Some(unidade) = c.ocupante else { continue };
                    if c.resultado == "ok" {
                        passada.respondida |= c.consumidor.is_none() && c.encaixe == TRATAR_ENTRADA;
                        passada.ocupantes.insert(((c.consumidor, c.encaixe), unidade));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Fração das assinaturas da janela anterior que voltaram na atual.
    fn taxas(&self) -> Option<[f64; 2]> {
        if self.anterior.is_empty() {
            return None;
        }
        Some([0, 1].map(|n| {
            let antes: HashSet<_> = self.anterior.iter().map(|p| p.assinaturas[n]).collect();
            let agora: HashSet<_> = self.atual.iter().map(|p| p.assinaturas[n]).collect();
            antes.intersection(&agora).count() as f64 / antes.len() as f64
        }))
    }

    /// Chamado ao fim de cada entrada. Se ela fechou uma janela em queda, um
    /// item por (entrada que não voltou, posto, unidade que respondeu).
    pub fn perdidos(&self) -> Vec<(Posto, String)> {
        if self.atual.len() != self.janela {
            return Vec::new();
        }
        let (Some(antes), Some(agora)) = (self.taxa, self.taxas()) else { return Vec::new() };
        let caiu = [0, 1].map(|n| agora[n] < antes[n] * (1.0 - QUEDA));
        let voltaram = [0, 1].map(|n| self.atual.iter().map(|p| p.assinaturas[n]).collect::<HashSet<_>>());
        self.anterior
            .iter()
            .filter(|p| p.respondida && [0, 1].iter().any(|&n| caiu[n] && !voltaram[n].contains(&p.assinaturas[n])))
            .flat_map(|p| p.ocupantes.iter().cloned())
            .collect()
    }
}
