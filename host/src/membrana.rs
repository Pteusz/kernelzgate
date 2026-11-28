//! Membrana: tudo o que uma unidade pede ao host passa por aqui.

use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::anyhow;
use serde::{Deserialize, Serialize};
use wasmtime::component::{ComponentType, Lift, Linker, Lower};
use wasmtime::StoreContextMut;

use crate::base::{Base, HOST, TAMANHO_CHAVE, TAMANHO_VALOR};
use crate::chamada::Mundo;
use crate::juiz;
use crate::motor::{erro, Estado};

/// Interfaces que o próprio host oferece: não são encaixes entre unidades.
pub const DO_HOST: [&str; 2] = ["kernelzgate:nucleo/base@0.1.0", "kernelzgate:nucleo/efeito@0.1.0"];

/// Arquivo da instância onde `registrar-externo` escreve.
pub const ARQUIVO_EXTERNO: &str = "externo.log";

pub type Diario = Arc<Mutex<Base>>;

pub fn abrir(diario: &Diario) -> MutexGuard<'_, Base> {
    diario.lock().unwrap_or_else(|e| e.into_inner())
}

/// Contexto de uma chamada: quem está chamando e em nome de qual entrada.
pub struct Contexto {
    pub mundo: Arc<Mundo>,
    /// Hash da unidade em execução. Define o único namespace que ela alcança.
    pub dono: String,
    pub origem: u64,
    /// Um encaixe desta chamada quebrou: a falha não é desta unidade.
    pub quebrou_dependencia: bool,
    /// Dentro de um verificador ou confirmador: nenhum efeito.
    pub juiz: bool,
    /// Pedidos `async` desta chamada atravessam um por vez, para o combustível
    /// fechar e o replay ver a mesma ordem.
    pub fila: Arc<tokio::sync::Mutex<()>>,
}

/// Resposta de um efeito, como fica no log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ComponentType, Lower)]
#[component(variant)]
#[serde(rename_all = "kebab-case")]
pub enum Resposta {
    #[component(name = "feito")]
    Feito(Vec<u8>),
    #[component(name = "recusado")]
    Recusado,
    #[component(name = "nao-ligado")]
    NaoLigado,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Efetuado {
    pub tipo: String,
    pub resposta: Resposta,
}

/// Quem executa os efeitos: o mundo de fora, ou o que o log já respondeu.
pub enum Efeitos {
    /// Arquivo onde `registrar-externo` escreve.
    Reais(PathBuf),
    /// Replay: as respostas gravadas da entrada, em ordem. Nada sai do processo.
    Gravados(Mutex<VecDeque<Resposta>>),
    /// Ensaio: nada é executado.
    Nenhum,
}

#[derive(ComponentType, Lift)]
#[component(record)]
struct Pedido {
    tipo: String,
    reversivel: bool,
    carga: Vec<u8>,
}

/// O host classifica pelo tipo. `None` = não existe.
fn reversivel(tipo: &str) -> Option<bool> {
    match tipo {
        "relogio" => Some(true),
        "registrar-externo" => Some(false),
        _ => None,
    }
}

/// `Some` = negado. A unidade só consegue tornar a classe mais estrita.
async fn negar(mundo: &Arc<Mundo>, p: &Pedido, origem: u64, de_juiz: bool) -> anyhow::Result<Option<Resposta>> {
    let Some(classe) = reversivel(&p.tipo) else { return Ok(Some(Resposta::Recusado)) };
    if de_juiz {
        return Ok(Some(Resposta::Recusado));
    }
    if classe && p.reversivel {
        return Ok(None);
    }
    Ok(match juiz::confirmar(mundo, &p.tipo, p.reversivel, &p.carga, origem).await? {
        None => Some(Resposta::NaoLigado),
        Some(false) => Some(Resposta::Recusado),
        Some(true) => None,
    })
}

fn executar(tipo: &str, carga: &[u8], externo: &PathBuf) -> anyhow::Result<Resposta> {
    Ok(match tipo {
        "relogio" => {
            let ms = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
            Resposta::Feito(ms.to_string().into_bytes())
        }
        "registrar-externo" => {
            let mut a = std::fs::OpenOptions::new().create(true).append(true).open(externo)?;
            a.write_all(&[carga, b"\n"].concat())?;
            Resposta::Feito(Vec::new())
        }
        _ => Resposta::Recusado,
    })
}

async fn pedir(mundo: Arc<Mundo>, p: Pedido, origem: u64, de_juiz: bool) -> anyhow::Result<Resposta> {
    let negado = negar(&mundo, &p, origem, de_juiz).await?;
    // Retira só aqui: pedidos aninhados são gravados antes de quem os causou.
    let gravada = match &*mundo.efeitos {
        Efeitos::Reais(_) | Efeitos::Nenhum => None,
        Efeitos::Gravados(fila) => {
            let proxima = fila.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
            Some(proxima.ok_or_else(|| anyhow!("replay: efeito sem resposta gravada"))?)
        }
    };
    let resposta = match (negado, gravada, &*mundo.efeitos) {
        (Some(r), _, _) | (None, Some(r), _) => r,
        (None, None, Efeitos::Reais(externo)) => executar(&p.tipo, &p.carga, externo)?,
        (None, None, _) => Resposta::Recusado,
    };
    let feito = Efetuado { tipo: p.tipo, resposta: resposta.clone() };
    abrir(&mundo.diario).inserir(HOST, "efeito", &serde_json::to_vec(&feito)?, origem)?;
    Ok(resposta)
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

/// `efeito_assincrono`: a unidade declarou `pedir: async func`.
pub fn ligar(linker: &mut Linker<Estado<Contexto>>, efeito_assincrono: bool) -> anyhow::Result<()> {
    let mut base = linker.instance("kernelzgate:nucleo/base@0.1.0").map_err(erro)?;
    base.func_wrap("gravar", |loja: Loja, (chave, valor): (String, Vec<u8>)| {
        let c = &loja.data().contexto;
        let r = if !chave_valida(&chave) {
            Err(ErroBase::ForaDoNamespace)
        } else if chave.len() > TAMANHO_CHAVE || valor.len() > TAMANHO_VALOR {
            Err(ErroBase::TamanhoExcedido)
        } else if !c.mundo.linhagens.grava(&c.dono) {
            // Versão sucedida: as chaves já não são dela.
            Err(ErroBase::ForaDoNamespace)
        } else {
            let dono = c.mundo.linhagens.dados(&c.dono);
            Ok(abrir(&c.mundo.diario).inserir(dono, &chave, &valor, c.origem).map_err(falha)?.versao)
        };
        Ok((r,))
    })
    .map_err(erro)?;
    base.func_wrap("ler", |loja: Loja, (chave,): (String,)| {
        let c = &loja.data().contexto;
        let dono = c.mundo.linhagens.dados(&c.dono);
        let v = if chave_valida(&chave) { abrir(&c.mundo.diario).ler(dono, &chave).map_err(falha)? } else { None };
        Ok((v,))
    })
    .map_err(erro)?;
    let mut efeito = linker.instance("kernelzgate:nucleo/efeito@0.1.0").map_err(erro)?;
    if efeito_assincrono {
        efeito
            .func_wrap_concurrent("pedir", |acesso, (p,): (Pedido,)| {
                Box::pin(async move {
                    let (mundo, origem, de_juiz, fila) = acesso.with(|mut a| {
                        let c = &a.data_mut().contexto;
                        (c.mundo.clone(), c.origem, c.juiz, c.fila.clone())
                    });
                    let _vez = fila.lock().await;
                    Ok((pedir(mundo, p, origem, de_juiz).await.map_err(falha)?,))
                })
            })
            .map_err(erro)?;
    } else {
        efeito
            .func_wrap_async("pedir", |loja: Loja, (p,): (Pedido,)| {
                let c = &loja.data().contexto;
                let (mundo, origem, de_juiz) = (c.mundo.clone(), c.origem, c.juiz);
                Box::new(async move { Ok((pedir(mundo, p, origem, de_juiz).await.map_err(falha)?,)) })
            })
            .map_err(erro)?;
    }
    Ok(())
}
