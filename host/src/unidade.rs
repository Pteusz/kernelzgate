//! Unidade: componente .wasm identificado pelo SHA-256 do arquivo.

use std::sync::Arc;

use anyhow::Result;
use sha2::{Digest, Sha256};
use wasmtime::component::Component;

use crate::motor::Motor;

pub const TRATAR_ENTRADA: &str = "kernelzgate:nucleo/tratar-entrada@0.1.0";

pub struct Unidade {
    pub hash: String,
    pub componente: Arc<Component>,
    /// Interfaces exportadas, pelo nome completo.
    pub exporta: Vec<String>,
}

pub fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

impl Unidade {
    pub fn carregar(motor: &Motor, bytes: &[u8]) -> Result<Unidade> {
        let componente = motor.compilar(bytes)?;
        let exporta = componente.component_type().exports(&motor.engine).map(|(n, _)| n.to_string()).collect();
        Ok(Unidade { hash: hash(bytes), componente, exporta })
    }
}
