//! Unidade: componente .wasm identificado pelo SHA-256 do arquivo.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::Result;
use sha2::{Digest, Sha256};
use wasmtime::component::types::ComponentItem;
use wasmtime::component::Component;

use crate::forma::Interface;
use crate::membrana::DO_HOST;
use crate::motor::Motor;

/// Interface do ensaio de herança. Não ocupa encaixe nenhum.
pub const ESTADO: &str = "kernelzgate:nucleo/estado@0.1.0";

pub struct Unidade {
    pub hash: String,
    pub componente: Arc<Component>,
    /// Encaixes: interfaces importadas que outra unidade precisa ocupar.
    pub importa: BTreeMap<String, Interface>,
    /// Exporta `estado`: sabe responder a um ensaio.
    pub le_estado: bool,
    /// Interfaces exportadas, pelo nome completo.
    pub exporta: BTreeMap<String, Interface>,
    /// Motivo pelo qual a unidade nunca pode rodar neste host.
    pub problema: Option<String>,
}

pub fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn do_substrato(nome: &str) -> bool {
    nome.starts_with("wasi:") || DO_HOST.contains(&nome)
}

impl Unidade {
    pub fn carregar(motor: &Motor, bytes: &[u8]) -> Result<Unidade> {
        let componente = motor.compilar(bytes)?;
        let tipo = componente.component_type();
        let mut problema = None;

        let mut importa = BTreeMap::new();
        for (nome, externo) in tipo.imports(&motor.engine) {
            if do_substrato(nome) {
                continue;
            }
            match externo.ty {
                ComponentItem::ComponentInstance(i) => match Interface::ler(&motor.engine, &i) {
                    Ok(Some(i)) => {
                        importa.insert(nome.to_string(), i);
                    }
                    Ok(None) => {}
                    Err(e) => problema = Some(format!("import {nome}: {e}")),
                },
                ComponentItem::Type(_) => {}
                _ => problema = Some(format!("import {nome}: só interfaces viram encaixe")),
            }
        }

        let mut exporta = BTreeMap::new();
        let mut le_estado = false;
        for (nome, externo) in tipo.exports(&motor.engine) {
            if nome == ESTADO {
                le_estado = true;
                continue;
            }
            if do_substrato(nome) {
                continue;
            }
            // Um export que o V1 não representa só não é candidato a nada.
            if let ComponentItem::ComponentInstance(i) = externo.ty {
                if let Ok(Some(i)) = Interface::ler(&motor.engine, &i) {
                    exporta.insert(nome.to_string(), i);
                }
            }
        }
        Ok(Unidade { hash: hash(bytes), componente, importa, exporta, le_estado, problema })
    }
}
