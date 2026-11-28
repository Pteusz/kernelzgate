//! O laço: entrada → chamada → carimbo. Usado pela instância e pelo replay.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use wasmtime::component::Val;

use crate::base::{Base, HOST};
use crate::membrana::{self, abrir, Contexto, Diario};
use crate::motor::{self, Limites, Motor};
use crate::unidade::{Unidade, TRATAR_ENTRADA};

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
    pub ocupante: Option<String>,
    pub combustivel_usado: u64,
    pub folga: f32,
    /// `ok`, `quebra:<motivo>` ou `nao-ligado`.
    pub resultado: String,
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
    rt: tokio::runtime::Runtime,
}

impl Nucleo {
    pub fn novo(motor: Motor, base: Base) -> Result<Nucleo> {
        Ok(Nucleo {
            motor,
            diario: Arc::new(Mutex::new(base)),
            unidades: BTreeMap::new(),
            limites: Limites::default(),
            rt: tokio::runtime::Builder::new_current_thread().enable_time().build()?,
        })
    }

    fn registrar(&self, chave: &str, valor: &impl Serialize, origem: u64) -> Result<u64> {
        Ok(abrir(&self.diario).inserir(HOST, chave, &serde_json::to_vec(valor)?, origem)?.seq)
    }

    /// Grava o conjunto de unidades quando muda: é o que o replay precisa saber.
    fn registrar_unidades(&self) -> Result<()> {
        let atual = serde_json::to_vec(&self.unidades.keys().collect::<Vec<_>>())?;
        let diario = abrir(&self.diario);
        if diario.ler(HOST, "unidades")?.as_deref() != Some(&atual[..]) {
            diario.inserir(HOST, "unidades", &atual, 0)?;
        }
        Ok(())
    }

    pub fn processar(&self, entrada: &Entrada) -> Result<(u64, Saida)> {
        self.registrar_unidades()?;
        let origem = self.registrar("entrada", entrada, 0)?;
        let ocupante = self.unidades.values().find(|u| u.exporta.iter().any(|e| e == TRATAR_ENTRADA));
        let Some(unidade) = ocupante else {
            let carimbo = Carimbo {
                encaixe: TRATAR_ENTRADA.into(),
                ocupante: None,
                combustivel_usado: 0,
                folga: 0.0,
                resultado: "nao-ligado".into(),
            };
            self.registrar("carimbo", &carimbo, origem)?;
            return Ok((origem, Saida::NaoLigado("nenhuma unidade exporta tratar-entrada".into())));
        };
        let (resultado, combustivel_usado) = self.rt.block_on(self.tratar(unidade, entrada, origem));
        let (rotulo, saida) = match resultado {
            Ok(bytes) => ("ok".to_string(), Saida::Ok(bytes)),
            Err(m) => (format!("quebra:{m}"), Saida::Quebra(m)),
        };
        let carimbo = Carimbo {
            encaixe: TRATAR_ENTRADA.into(),
            ocupante: Some(unidade.hash.clone()),
            combustivel_usado,
            folga: 1.0,
            resultado: rotulo,
        };
        self.registrar("carimbo", &carimbo, origem)?;
        Ok((origem, saida))
    }

    async fn tratar(&self, unidade: &Unidade, entrada: &Entrada, origem: u64) -> (Result<Vec<u8>, String>, u64) {
        let arg = Val::Record(vec![
            ("emissor".into(), Val::String(entrada.emissor.clone())),
            ("tipo".into(), Val::String(entrada.tipo.clone())),
            ("carga".into(), bytes_para_val(&entrada.carga)),
        ]);
        let (r, usado) = self.chamar(unidade, TRATAR_ENTRADA, "tratar", &[arg], 1, origem).await;
        (r.and_then(|v| val_para_bytes(&v[0]).map_err(|e| e.to_string())), usado)
    }

    /// Chama `interface.funcao` numa instância nova da unidade.
    /// Devolve o resultado (ou o motivo da quebra) e o combustível usado.
    async fn chamar(
        &self,
        unidade: &Unidade,
        interface: &str,
        funcao: &str,
        args: &[Val],
        resultados: usize,
        origem: u64,
    ) -> (Result<Vec<Val>, String>, u64) {
        let contexto = Contexto { diario: self.diario.clone(), dono: unidade.hash.clone(), origem };
        let mut loja = match motor::nova_store(&self.motor, self.limites, contexto) {
            Ok(l) => l,
            Err(e) => return (Err(format!("montagem: {e}")), 0),
        };
        // O epoch corta código em execução; o prazo corta esperas no host.
        let prazo = Duration::from_millis(self.limites.epocas.saturating_mul(20).min(600_000));
        let chamada = async {
            let mut linker = motor::novo_linker(&self.motor).map_err(Falha::Montagem)?;
            membrana::ligar(&mut linker).map_err(Falha::Montagem)?;
            let inst = linker.instantiate_async(&mut loja, &unidade.componente).await?;
            let iface = inst
                .get_export_index(&mut loja, None, interface)
                .ok_or_else(|| Falha::Montagem(anyhow!("sem a interface {interface}")))?;
            let f = inst
                .get_export_index(&mut loja, Some(&iface), funcao)
                .and_then(|i| inst.get_func(&mut loja, i))
                .ok_or_else(|| Falha::Montagem(anyhow!("sem a função {funcao}")))?;
            let mut saida = vec![Val::Bool(false); resultados];
            f.call_async(&mut loja, args, &mut saida).await?;
            Ok::<_, Falha>(saida)
        };
        let r = match tokio::time::timeout(prazo, chamada).await {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(Falha::Wasm(e))) => Err(motor::motivo(&e).to_string()),
            Ok(Err(Falha::Montagem(e))) => Err(format!("montagem: {e}")),
            Err(_) => Err("tempo".to_string()),
        };
        let usado = self.limites.combustivel.saturating_sub(loja.get_fuel().unwrap_or(0));
        (r, usado)
    }
}

enum Falha {
    Montagem(anyhow::Error),
    Wasm(wasmtime::Error),
}

impl From<wasmtime::Error> for Falha {
    fn from(e: wasmtime::Error) -> Self {
        Falha::Wasm(e)
    }
}

fn bytes_para_val(b: &[u8]) -> Val {
    Val::List(b.iter().map(|b| Val::U8(*b)).collect())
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
