//! Uma chamada = instância nova de uma unidade ligada. Os encaixes dela viram
//! funções do host que chamam o ocupante, convertendo pelo adaptador.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use anyhow::anyhow;
use wasmtime::component::types::ComponentItem;
use wasmtime::component::{Component, Linker, Val};
use wasmtime::AsContextMut;

use crate::adaptador::{converter, PlanoFuncao};
use crate::encaixe::Ligacao;
use crate::juiz::{self, Juizes};
use crate::linhagem::Linhagens;
use crate::membrana::{self, Contexto, Diario, Efeitos, DO_HOST};
use crate::motor::{self, erro, Estado, Limites, Motor};
use crate::nucleo::{carimbar, Carimbo};

/// O que toda chamada de uma entrada compartilha.
pub struct Mundo {
    pub motor: Motor,
    pub diario: Diario,
    pub limites: Limites,
    pub juizes: Juizes,
    pub efeitos: Arc<Efeitos>,
    pub linhagens: Arc<Linhagens>,
}

pub struct Chamada {
    /// Resultado, ou o motivo da quebra.
    pub resultado: Result<Vec<Val>, String>,
    pub combustivel_usado: u64,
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

/// Chama `interface.funcao` da unidade ligada, com o combustível dado.
pub fn chamar(
    mundo: Arc<Mundo>,
    ligacao: Arc<Ligacao>,
    interface: String,
    funcao: String,
    args: Vec<Val>,
    resultados: usize,
    origem: u64,
    combustivel: u64,
    de_juiz: bool,
) -> Pin<Box<dyn Future<Output = Chamada> + Send>> {
    Box::pin(async move {
        let combustivel = if ligacao.ultimo_recurso {
            combustivel.min(mundo.limites.combustivel / 2)
        } else {
            combustivel
        };
        let contexto = Contexto {
            mundo: mundo.clone(),
            dono: ligacao.unidade.hash.clone(),
            origem,
            quebrou_dependencia: false,
            juiz: de_juiz,
            fila: Default::default(),
        };
        let limites = Limites { combustivel, ..mundo.limites };
        let mut loja = match motor::nova_store(&mundo.motor, limites, contexto) {
            Ok(l) => l,
            Err(e) => return Chamada { resultado: Err(format!("montagem: {e}")), combustivel_usado: 0 },
        };
        // O epoch corta código em execução; o prazo corta esperas no host.
        let prazo = Duration::from_millis(limites.epocas.saturating_mul(20).min(600_000));
        let trabalho = async {
            let mut linker = motor::novo_linker(&mundo.motor).map_err(Falha::Montagem)?;
            let componente = &ligacao.unidade.componente;
            membrana::ligar(&mut linker, e_assincrona(componente, DO_HOST[1], "pedir"))
                .map_err(Falha::Montagem)?;
            ligar_encaixes(&mut linker, &ligacao).map_err(Falha::Montagem)?;
            let inst = linker.instantiate_async(&mut loja, &ligacao.unidade.componente).await?;
            let iface = inst
                .get_export_index(&mut loja, None, &interface)
                .ok_or_else(|| Falha::Montagem(anyhow!("sem a interface {interface}")))?;
            let f = inst
                .get_export_index(&mut loja, Some(&iface), &funcao)
                .and_then(|i| inst.get_func(&mut loja, i))
                .ok_or_else(|| Falha::Montagem(anyhow!("sem a função {funcao}")))?;
            let mut saida = vec![Val::Bool(false); resultados];
            f.call_async(&mut loja, &args, &mut saida).await?;
            Ok::<_, Falha>(saida)
        };
        let r = match tokio::time::timeout(prazo, trabalho).await {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(Falha::Wasm(e))) => Err(motor::motivo(&e).to_string()),
            Ok(Err(Falha::Montagem(e))) => Err(format!("montagem: {e}")),
            Err(_) => Err("tempo".to_string()),
        };
        // A quebra de quem foi chamado não é culpa de quem chamou.
        let r = r.map_err(|m| if loja.data().contexto.quebrou_dependencia { "dependencia".into() } else { m });
        let combustivel_usado = combustivel.saturating_sub(loja.get_fuel().unwrap_or(0));
        Chamada { resultado: r, combustivel_usado }
    })
}

/// A unidade declarou este import como `async func`?
fn e_assincrona(componente: &Component, import: &str, funcao: &str) -> bool {
    let engine = componente.engine();
    let tipo = componente.component_type();
    let Some(externo) = tipo.get_import(engine, import) else { return false };
    let ComponentItem::ComponentInstance(i) = externo.ty else { return false };
    let achada = i.get_export(engine, funcao);
    matches!(achada.map(|e| e.ty), Some(ComponentItem::ComponentFunc(f)) if f.async_())
}

/// O que se precisa saber para atender uma função de um encaixe.
struct Alvo {
    import: String,
    interface: String,
    ligacao: Arc<Ligacao>,
    plano: PlanoFuncao,
}

/// Quem está pedindo, lido do estado da chamada.
struct Pedinte {
    mundo: Arc<Mundo>,
    consumidor: String,
    origem: u64,
    combustivel: u64,
    de_juiz: bool,
}

fn pedinte(mut loja: impl AsContextMut<Data = Estado<Contexto>>) -> wasmtime::Result<Pedinte> {
    let loja = loja.as_context_mut();
    let c = &loja.data().contexto;
    Ok(Pedinte {
        mundo: c.mundo.clone(),
        consumidor: c.dono.clone(),
        origem: c.origem,
        combustivel: loja.get_fuel()?,
        de_juiz: c.juiz,
    })
}

fn falha(e: anyhow::Error) -> wasmtime::Error {
    wasmtime::Error::msg(format!("{e:#}"))
}

/// Chama o ocupante e carimba a passagem. Devolve os resultados já convertidos
/// (`None` = o ocupante quebrou) e o combustível gasto.
async fn passar(alvo: &Alvo, p: &Pedinte, args: &[Val]) -> wasmtime::Result<(Option<Vec<Val>>, u64)> {
    let convertidos = alvo
        .plano
        .params
        .iter()
        .map(|(i, plano)| converter(plano, &args[*i]))
        .collect::<anyhow::Result<Vec<_>>>()
        .map_err(falha)?;
    let funcao = &alvo.ligacao.unidade.exporta[&alvo.interface];
    let funcao = funcao.funcoes.iter().find(|f| f.nome == alvo.plano.destino);
    let resultados = usize::from(funcao.is_some_and(|f| f.resultado.is_some()));
    let c = chamar(
        p.mundo.clone(),
        alvo.ligacao.clone(),
        alvo.interface.clone(),
        alvo.plano.destino.clone(),
        convertidos,
        resultados,
        p.origem,
        p.combustivel,
        p.de_juiz,
    )
    .await;
    let (mut folga, mut saida, mut resultado) = (1.0, None, "ok".to_string());
    match c.resultado {
        Ok(v) => {
            let v = match &alvo.plano.resultado {
                Some(plano) => vec![converter(plano, &v[0]).map_err(falha)?],
                None => Vec::new(),
            };
            // O verificador vê o que quem pediu vê. Passagens de um juiz não são julgadas.
            let veredito = if p.de_juiz {
                Ok(1.0)
            } else {
                let (antes, depois) = (juiz::em_json(args), juiz::em_json(&v));
                juiz::verificar(&p.mundo, &alvo.import, &antes, &depois, p.origem).await.map_err(falha)?
            };
            match veredito {
                Ok(f) => (folga, saida) = (f, Some(v)),
                Err(m) => (folga, resultado) = (0.0, format!("quebra:{m}")),
            }
        }
        Err(m) => resultado = format!("quebra:{m}"),
    }
    let carimbo = Carimbo {
        encaixe: alvo.import.clone(),
        consumidor: Some(p.consumidor.clone()),
        ocupante: Some(alvo.ligacao.unidade.hash.clone()),
        combustivel_usado: c.combustivel_usado,
        folga,
        resultado,
    };
    carimbar(&p.mundo.diario, &carimbo, p.origem).map_err(falha)?;
    Ok((saida, c.combustivel_usado))
}

/// Desconta o que o ocupante gastou do que quem pediu tem agora.
fn descontar(mut loja: impl AsContextMut<Data = Estado<Contexto>>, usado: u64) -> wasmtime::Result<()> {
    let mut loja = loja.as_context_mut();
    let resta = loja.get_fuel()?;
    loja.set_fuel(resta.saturating_sub(usado))
}

fn entregar(saida: Option<Vec<Val>>, destino: &mut [Val], contexto: &mut Contexto) -> wasmtime::Result<()> {
    let Some(saida) = saida else {
        contexto.quebrou_dependencia = true;
        return Err(wasmtime::Error::msg("dependencia"));
    };
    for (d, v) in destino.iter_mut().zip(saida) {
        *d = v;
    }
    Ok(())
}

fn ligar_encaixes(linker: &mut Linker<Estado<Contexto>>, ligacao: &Ligacao) -> anyhow::Result<()> {
    // Instâncias importadas só pelos tipos também precisam existir no linker.
    let engine = linker.engine().clone();
    for (nome, externo) in ligacao.unidade.componente.component_type().imports(&engine) {
        let ComponentItem::ComponentInstance(i) = externo.ty else { continue };
        let tem_funcao = i.exports(&engine).any(|(_, e)| matches!(e.ty, ComponentItem::ComponentFunc(_)));
        if !tem_funcao && !nome.starts_with("wasi:") && !DO_HOST.contains(&nome) {
            linker.instance(nome).map_err(erro)?;
        }
    }
    for (import, elo) in &ligacao.elos {
        let mut instancia = linker.instance(import).map_err(erro)?;
        for (nome, plano) in &elo.fecho.plano {
            let alvo = Arc::new(Alvo {
                import: import.clone(),
                interface: elo.interface.clone(),
                ligacao: elo.alvo.clone(),
                plano: plano.clone(),
            });
            // O jeito de atender segue o que quem pede declarou; o ocupante pode
            // ser do outro jeito.
            if e_assincrona(&ligacao.unidade.componente, import, nome) {
                instancia
                    .func_new_concurrent(nome, move |acesso, _, args, destino| {
                        let alvo = alvo.clone();
                        Box::pin(async move {
                            let fila = acesso.with(|mut a| a.data_mut().contexto.fila.clone());
                            let _vez = fila.lock().await;
                            let p = acesso.with(|a| pedinte(a))?;
                            let (saida, usado) = passar(&alvo, &p, args).await?;
                            acesso.with(|mut a| {
                                descontar(&mut a, usado)?;
                                entregar(saida, destino, &mut a.data_mut().contexto)
                            })
                        })
                    })
                    .map_err(erro)?;
            } else {
                instancia
                    .func_new_async(nome, move |mut loja, _, args, destino| {
                        let alvo = alvo.clone();
                        Box::new(async move {
                            let p = pedinte(&mut loja)?;
                            let (saida, usado) = passar(&alvo, &p, args).await?;
                            descontar(&mut loja, usado)?;
                            entregar(saida, destino, &mut loja.data_mut().contexto)
                        })
                    })
                    .map_err(erro)?;
            }
        }
    }
    Ok(())
}
