//! Replay: reexecuta as entradas gravadas numa base nova e compara evento a evento.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{bail, Context, Result};

use crate::base::{Base, Evento, HOST};
use crate::instancia::{nome_de, ARQUIVO_BASE, PASTA_OBJETOS};
use crate::linhagem::{ENSAIO, FUNDACAO};
use crate::membrana::{abrir, Efeitos, Efetuado};
use crate::motor::Motor;
use crate::nucleo::{Carimbo, Entrada, Nucleo};
use crate::unidade::Unidade;

#[derive(Debug)]
pub struct Relatorio {
    pub eventos: usize,
    pub entradas: usize,
    /// Entradas com quebra por tempo: dependem da máquina, são copiadas.
    pub nao_reexecutadas: usize,
}

pub fn replay(motor: Motor, pasta: &Path, ate: u64) -> Result<Relatorio> {
    let arquivo = pasta.join(ARQUIVO_BASE);
    if !arquivo.exists() {
        bail!("{} não tem base", pasta.display());
    }
    let nome = nome_de(pasta)?;
    let gravados = Base::abrir(&arquivo, &nome)?.eventos(u64::MAX)?;
    let semfila = Efeitos::Gravados(Mutex::default());
    let mut nucleo = Nucleo::novo(motor, Base::em_memoria(&nome)?, semfila)?;
    // Ensaios não são refeitos: o resultado gravado é um fato do log.
    nucleo.admissoes = Some(VecDeque::new());
    let mut compiladas: HashMap<String, Arc<Unidade>> = HashMap::new();
    let mut conjunto: Vec<String> = Vec::new();
    let (mut entradas, mut nao_reexecutadas) = (0, 0);

    for e in gravados.iter().filter(|e| e.dono == HOST && e.seq <= ate) {
        match e.chave.as_str() {
            "unidades" => conjunto = serde_json::from_slice(&e.valor)?,
            "janela" => nucleo.janela = serde_json::from_slice(&e.valor)?,
            FUNDACAO | ENSAIO => {
                if let Some(a) = &mut nucleo.admissoes {
                    a.push_back((e.chave.clone(), e.valor.clone()));
                }
            }
            "entrada" => {
                entradas += 1;
                let mut unidades = BTreeMap::new();
                for hash in &conjunto {
                    if !compiladas.contains_key(hash) {
                        let objeto = pasta.join(PASTA_OBJETOS).join(format!("{hash}.wasm"));
                        let bytes = std::fs::read(&objeto).with_context(|| format!("falta a unidade {hash}"))?;
                        compiladas.insert(hash.clone(), Arc::new(Unidade::carregar(&nucleo.motor, &bytes)?));
                    }
                    unidades.insert(hash.clone(), compiladas[hash].clone());
                }
                nucleo.unidades = unidades;
                let da_entrada = bloco(&gravados, e.seq);
                if depende_do_relogio(&da_entrada) {
                    nao_reexecutadas += 1;
                    // A cópia já leva os eventos de linhagem pendentes.
                    nucleo.admissoes = Some(VecDeque::new());
                    copiar(&nucleo, &gravados, &da_entrada)?;
                } else {
                    nucleo.efeitos = Arc::new(Efeitos::Gravados(Mutex::new(respostas(&da_entrada)?)));
                    nucleo.processar(&serde_json::from_slice::<Entrada>(&e.valor)?)?;
                }
            }
            _ => {}
        }
    }

    let esperados: Vec<&Evento> = gravados.iter().filter(|e| e.seq <= ate).collect();
    let obtidos = abrir(&nucleo.diario).eventos(ate)?;
    for (a, b) in esperados.iter().zip(&obtidos) {
        if *a != b {
            bail!("replay diverge no seq {}:\n gravado: {}\n obtido:  {}", a.seq, descrever(a), descrever(b));
        }
    }
    if esperados.len() != obtidos.len() {
        bail!("replay diverge: {} eventos gravados, {} obtidos", esperados.len(), obtidos.len());
    }
    Ok(Relatorio { eventos: obtidos.len(), entradas, nao_reexecutadas })
}

/// Eventos gravados enquanto a entrada de `seq` era atendida.
fn bloco(gravados: &[Evento], seq: u64) -> Vec<&Evento> {
    let abre = |e: &Evento| {
        e.dono == HOST && matches!(e.chave.as_str(), "entrada" | "unidades" | "janela" | FUNDACAO | ENSAIO)
    };
    gravados.iter().filter(|e| e.seq > seq).take_while(|e| !abre(e)).collect()
}

/// Respostas de efeito gravadas para uma entrada.
fn respostas(eventos: &[&Evento]) -> Result<VecDeque<crate::membrana::Resposta>> {
    eventos
        .iter()
        .filter(|e| e.dono == HOST && e.chave == "efeito")
        .map(|e| Ok(serde_json::from_slice::<Efetuado>(&e.valor)?.resposta))
        .collect()
}

fn depende_do_relogio(eventos: &[&Evento]) -> bool {
    eventos.iter().any(|e| {
        e.dono == HOST
            && e.chave == "carimbo"
            && serde_json::from_slice::<Carimbo>(&e.valor).is_ok_and(|c| c.resultado == "quebra:tempo")
    })
}

/// Copia o que falta até o último evento da entrada.
fn copiar(nucleo: &Nucleo, gravados: &[Evento], da_entrada: &[&Evento]) -> Result<()> {
    let base = abrir(&nucleo.diario);
    let feito = base.eventos(u64::MAX)?.last().map_or(0, |e| e.seq);
    let fim = da_entrada.last().map_or(0, |e| e.seq);
    for e in gravados.iter().filter(|e| e.seq > feito && e.seq <= fim) {
        let origem = if e.origem == e.seq { 0 } else { e.origem };
        base.inserir(&e.dono, &e.chave, &e.valor, origem)?;
    }
    Ok(())
}

fn descrever(e: &Evento) -> String {
    format!(
        "dono={} chave={} versao={} origem={} valor={}",
        e.dono,
        e.chave,
        e.versao,
        e.origem,
        String::from_utf8_lossy(&e.valor)
    )
}
