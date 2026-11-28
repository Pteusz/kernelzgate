//! O laço: entrada → resolução → chamada → carimbo. Usado pela instância e pelo replay.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use wasmtime::component::Val;

use crate::base::{Base, HOST};
use crate::chamada::{chamar, Mundo};
use crate::encaixe::{Cache, Resolucao};
use crate::forma;
use crate::juiz::{self, bytes, Juizes, CONFIRMAR, VERIFICAR};
use crate::membrana::{abrir, Diario, Efeitos};
use crate::motor::{Limites, Motor};
use crate::placar::{Placar, Posto, NAO_VOLTOU, SEM_ATRIBUICAO};
use crate::recorrencia::{Recorrencia, JANELA_PADRAO};
use crate::unidade::Unidade;

/// Encaixe do host onde chega o que vem de fora.
pub const TRATAR_ENTRADA: &str = "kernelzgate:nucleo/tratar-entrada@0.1.0";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entrada {
    pub emissor: String,
    pub tipo: String,
    pub carga: Vec<u8>,
}

/// Uma passagem por um encaixe. `lamport` e `origem` são as colunas do evento.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Carimbo {
    pub encaixe: String,
    /// Quem pediu; `None` = o próprio host.
    pub consumidor: Option<String>,
    pub ocupante: Option<String>,
    pub combustivel_usado: u64,
    pub folga: f32,
    /// `ok`, `quebra:<motivo>` ou `nao-ligado`.
    pub resultado: String,
}

pub fn carimbar(diario: &Diario, carimbo: &Carimbo, origem: u64) -> Result<()> {
    abrir(diario).inserir(HOST, "carimbo", &serde_json::to_vec(carimbo)?, origem)?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub enum Saida {
    Ok(Vec<u8>),
    Quebra(String),
    NaoLigado(String),
}

pub struct Nucleo {
    pub motor: Motor,
    pub diario: Diario,
    pub unidades: BTreeMap<String, Arc<Unidade>>,
    pub limites: Limites,
    pub efeitos: Arc<Efeitos>,
    /// Entradas por janela de recorrência.
    pub janela: usize,
    recorrencia: Recorrencia,
    cache: Cache,
    placar: Placar,
    rt: tokio::runtime::Runtime,
}

impl Nucleo {
    pub fn novo(motor: Motor, base: Base, efeitos: Efeitos) -> Result<Nucleo> {
        Ok(Nucleo {
            motor,
            diario: Arc::new(Mutex::new(base)),
            unidades: BTreeMap::new(),
            limites: Limites::default(),
            efeitos: Arc::new(efeitos),
            janela: JANELA_PADRAO,
            recorrencia: Recorrencia::default(),
            cache: Cache::default(),
            placar: Placar::default(),
            rt: tokio::runtime::Builder::new_current_thread().enable_time().build()?,
        })
    }

    /// Contadores e titulares, em dia com a base.
    pub fn placar(&mut self) -> Result<&Placar> {
        self.placar.atualizar(&abrir(&self.diario))?;
        // Quem julga agora decide se o julgamento antigo de uma latente ainda vale.
        self.placar.julgando = None;
        let verificador = Resolucao::nova(&self.unidades, &mut self.cache, &self.placar)
            .do_host(&(None, VERIFICAR.into()), &forma::verificar())
            .map(|(l, _)| l.unidade.hash.clone());
        self.placar.julgando = Some(verificador);
        Ok(&self.placar)
    }

    /// Unidades que não rodam, com o motivo.
    pub fn nao_rodam(&mut self) -> Result<BTreeMap<String, String>> {
        self.placar()?;
        Ok(Resolucao::nova(&self.unidades, &mut self.cache, &self.placar).motivos())
    }

    /// Grava o conjunto de unidades e a janela quando mudam: é o que o replay precisa saber.
    fn registrar(&self) -> Result<()> {
        let atual = serde_json::to_vec(&self.unidades.keys().collect::<Vec<_>>())?;
        let diario = abrir(&self.diario);
        if diario.ler(HOST, "unidades")?.as_deref() != Some(&atual[..]) {
            diario.inserir(HOST, "unidades", &atual, 0)?;
        }
        let janela = serde_json::to_vec(&self.janela)?;
        let gravada = diario.ler(HOST, "janela")?;
        if gravada.map_or(self.janela != JANELA_PADRAO, |g| g != janela) {
            diario.inserir(HOST, "janela", &janela, 0)?;
        }
        Ok(())
    }

    pub fn processar(&mut self, entrada: &Entrada) -> Result<(u64, Saida)> {
        let (origem, saida) = self.responder(entrada)?;
        self.atribuir()?;
        Ok((origem, saida))
    }

    /// Se a entrada fechou uma janela em queda, cada entrada que não voltou
    /// desconta da passagem de menor folga, ou fica sem atribuição. Os
    /// carimbos levam a `origem` da entrada que não voltou.
    fn atribuir(&mut self) -> Result<()> {
        self.recorrencia.atualizar(&abrir(&self.diario))?;
        for (origem, escolhidas) in self.recorrencia.perdidos() {
            let carimbo = |(consumidor, encaixe): Posto, ocupante, resultado: &str| Carimbo {
                encaixe,
                consumidor,
                ocupante,
                combustivel_usado: 0,
                folga: 0.0,
                resultado: resultado.into(),
            };
            let carimbos: Vec<Carimbo> = match escolhidas {
                Some(e) => e.into_iter().map(|(posto, u)| carimbo(posto, Some(u), NAO_VOLTOU)).collect(),
                None => vec![carimbo((None, TRATAR_ENTRADA.into()), None, SEM_ATRIBUICAO)],
            };
            for c in carimbos {
                carimbar(&self.diario, &c, origem)?;
            }
        }
        Ok(())
    }

    fn responder(&mut self, entrada: &Entrada) -> Result<(u64, Saida)> {
        self.registrar()?;
        self.placar()?;
        let origem = abrir(&self.diario).inserir(HOST, "entrada", &serde_json::to_vec(entrada)?, 0)?.seq;
        let mut resolucao = Resolucao::nova(&self.unidades, &mut self.cache, &self.placar);
        let posto: Posto = (None, TRATAR_ENTRADA.into());
        let Some((ligacao, interface)) = resolucao.do_host(&posto, &forma::tratar_entrada()) else {
            let motivos: Vec<String> = resolucao
                .motivos()
                .iter()
                .map(|(hash, m)| format!("{}: {m}", &hash[..8]))
                .collect();
            let carimbo = Carimbo {
                encaixe: TRATAR_ENTRADA.into(),
                consumidor: None,
                ocupante: None,
                combustivel_usado: 0,
                folga: 0.0,
                resultado: "nao-ligado".into(),
            };
            carimbar(&self.diario, &carimbo, origem)?;
            let mut texto = String::from("tratar-entrada não ligado");
            if !motivos.is_empty() {
                texto = format!("{texto} ({})", motivos.join("; "));
            }
            return Ok((origem, Saida::NaoLigado(texto)));
        };
        let mut juiz_em = |encaixe: &str, forma| resolucao.do_host(&(None, encaixe.into()), &forma);
        let juizes = Juizes {
            verificador: juiz_em(VERIFICAR, forma::verificar()),
            confirmador: juiz_em(CONFIRMAR, forma::confirmar()),
        };
        let ocupante = ligacao.unidade.hash.clone();
        let arg = Val::Record(vec![
            ("emissor".into(), Val::String(entrada.emissor.clone())),
            ("tipo".into(), Val::String(entrada.tipo.clone())),
            ("carga".into(), bytes(&entrada.carga)),
        ]);
        let mundo = Arc::new(Mundo {
            motor: self.motor.clone(),
            diario: self.diario.clone(),
            limites: self.limites,
            juizes,
            efeitos: self.efeitos.clone(),
        });
        let combustivel = self.limites.combustivel;
        let (c, resultado) = self.rt.block_on(async {
            let c = chamar(mundo.clone(), ligacao, interface, "tratar".into(), vec![arg], 1, origem, combustivel, false).await;
            let resultado = match c.resultado.clone().and_then(|v| val_para_bytes(&v[0]).map_err(|e| e.to_string())) {
                Ok(b) => juiz::verificar(&mundo, TRATAR_ENTRADA, &entrada.carga, &b, origem).await?.map(|f| (f, b)),
                Err(m) => Err(m),
            };
            anyhow::Ok((c, resultado))
        })?;
        let (folga, rotulo, saida) = match resultado {
            Ok((folga, b)) => (folga, "ok".to_string(), Saida::Ok(b)),
            Err(m) => (0.0, format!("quebra:{m}"), Saida::Quebra(m)),
        };
        let carimbo = Carimbo {
            encaixe: TRATAR_ENTRADA.into(),
            consumidor: None,
            ocupante: Some(ocupante),
            combustivel_usado: c.combustivel_usado,
            folga,
            resultado: rotulo,
        };
        carimbar(&self.diario, &carimbo, origem)?;
        Ok((origem, saida))
    }
}

fn val_para_bytes(v: &Val) -> Result<Vec<u8>> {
    let Val::List(l) = v else { return Err(anyhow!("saída não é lista de bytes")) };
    l.iter()
        .map(|v| match v {
            Val::U8(b) => Ok(*b),
            _ => Err(anyhow!("saída não é lista de bytes")),
        })
        .collect()
}
