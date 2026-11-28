//! Membrana: tudo o que uma unidade pede ao host passa por aqui.

use std::sync::{Arc, Mutex, MutexGuard};

use wasmtime::component::{ComponentType, Linker, Lower};
use wasmtime::StoreContextMut;

use crate::base::{Base, TAMANHO_CHAVE, TAMANHO_VALOR};
use crate::chamada::Mundo;
use crate::motor::{erro, Estado};

/// Interfaces que o próprio host oferece: não são encaixes entre unidades.
pub const DO_HOST: [&str; 2] = ["kernelzgate:nucleo/base@0.1.0", "kernelzgate:nucleo/efeito@0.1.0"];

/// As do host que `ligar` já define no linker.
pub const DO_HOST_COM_FUNCOES: [&str; 1] = ["kernelzgate:nucleo/base@0.1.0"];

pub type Diario = Arc<Mutex<Base>>;

pub fn abrir(diario: &Diario) -> MutexGuard<'_, Base> {
    diario.lock().unwrap_or_else(|e| e.into_inner())
}

/// Contexto de uma chamada: quem está chamando e em nome de qual entrada.
pub struct Contexto {
    pub mundo: Arc<Mundo>,
    /// Hash da unidade em execução. É o único namespace que ela alcança.
    pub dono: String,
    pub origem: u64,
    /// Um encaixe desta chamada quebrou: a falha não é desta unidade.
    pub quebrou_dependencia: bool,
}

#[derive(ComponentType, Lower, Clone, Copy)]
#[component(enum)]
#[repr(u8)]
enum ErroBase {
    #[component(name = "fora-do-namespace")]
    ForaDoNamespace,
    #[component(name = "tamanho-excedido")]
    TamanhoExcedido,
}

fn chave_valida(chave: &str) -> bool {
    !chave.is_empty() && !chave.contains('/')
}

fn falha(e: anyhow::Error) -> wasmtime::Error {
    wasmtime::Error::msg(format!("{e:#}"))
}

type Loja<'a> = StoreContextMut<'a, Estado<Contexto>>;

pub fn ligar(linker: &mut Linker<Estado<Contexto>>) -> anyhow::Result<()> {
    let mut base = linker.instance("kernelzgate:nucleo/base@0.1.0").map_err(erro)?;
    base.func_wrap("gravar", |loja: Loja, (chave, valor): (String, Vec<u8>)| {
        let c = &loja.data().contexto;
        let r = if !chave_valida(&chave) {
            Err(ErroBase::ForaDoNamespace)
        } else if chave.len() > TAMANHO_CHAVE || valor.len() > TAMANHO_VALOR {
            Err(ErroBase::TamanhoExcedido)
        } else {
            Ok(abrir(&c.mundo.diario).inserir(&c.dono, &chave, &valor, c.origem).map_err(falha)?.versao)
        };
        Ok((r,))
    })
    .map_err(erro)?;
    base.func_wrap("ler", |loja: Loja, (chave,): (String,)| {
        let c = &loja.data().contexto;
        let v = if chave_valida(&chave) { abrir(&c.mundo.diario).ler(&c.dono, &chave).map_err(falha)? } else { None };
        Ok((v,))
    })
    .map_err(erro)?;
    Ok(())
}
