//! Adaptador gerado a partir do mapeamento: renomear, reordenar, descartar o
//! excedente e alargar números sem perda. É um plano que o host executa sobre os
//! valores; não há geração de código.

use std::collections::BTreeMap;

use anyhow::{anyhow, bail, Result};
use wasmtime::component::Val;

use crate::forma::{Forma, Interface, Item, Tipo};
use crate::primitivo::Mapa;

#[derive(Clone, Debug)]
pub enum Plano {
    Igual,
    Alargar(&'static str),
    Lista(Box<Plano>),
    Opcao(Box<Plano>),
    /// Para cada posição do destino: posição na origem.
    Tupla(Vec<(usize, Plano)>),
    /// Para cada campo do destino: nome e posição na origem.
    Registro(Vec<(String, usize, Plano)>),
    /// Por nome de caso da origem: nome no destino e conteúdo (None = descartar).
    Variante(BTreeMap<String, (String, Option<Box<Plano>>)>),
    Enumeracao(BTreeMap<String, String>),
    Bandeiras(BTreeMap<String, String>),
    Resultado(Option<Box<Plano>>, Option<Box<Plano>>),
}

#[derive(Clone, Debug)]
pub struct PlanoFuncao {
    /// Nome da função no ocupante.
    pub destino: String,
    /// Para cada parâmetro do ocupante: posição no pedido do encaixe.
    pub params: Vec<(usize, Plano)>,
    /// `None` = o encaixe não espera resultado.
    pub resultado: Option<Plano>,
}

/// Por nome de função do encaixe.
pub type PlanoInterface = BTreeMap<String, PlanoFuncao>;

/// `liga(origem, destino)`: o mapeamento põe estes dois nós em correspondência?
type Liga<'a> = dyn Fn(usize, usize) -> bool + 'a;

/// Liga direto: tipos idênticos.
pub fn identidade(encaixe: &Interface) -> PlanoInterface {
    encaixe
        .funcoes
        .iter()
        .map(|f| {
            let params = (0..f.params.len()).map(|i| (i, Plano::Igual)).collect();
            let resultado = f.resultado.as_ref().map(|_| Plano::Igual);
            (f.nome.clone(), PlanoFuncao { destino: f.nome.clone(), params, resultado })
        })
        .collect()
}

/// Monta o adaptador. `None` = algum campo exigido não tem origem no mapeamento.
/// Os argumentos vão do encaixe ao ocupante; o resultado volta.
pub fn adaptar(encaixe: &Interface, ocupante: &Interface, mapa: &Mapa) -> Option<PlanoInterface> {
    let ida = |o: usize, d: usize| mapa[o] == Some(d);
    let volta = |o: usize, d: usize| mapa[d] == Some(o);
    encaixe
        .funcoes
        .iter()
        .map(|f| {
            let g = ocupante.funcoes.iter().find(|g| mapa[f.no] == Some(g.no))?;
            let params = campos(&f.params, &g.params, &ida)?.into_iter().map(|(_, i, p)| (i, p)).collect();
            let resultado = match (&f.resultado, &g.resultado) {
                (Some(esperado), Some(dado)) => Some(plano(dado, esperado, &volta)?),
                (Some(_), None) => return None,
                (None, _) => None,
            };
            Some((f.nome.clone(), PlanoFuncao { destino: g.nome.clone(), params, resultado }))
        })
        .collect()
}

/// Cada campo (ou parâmetro) do destino precisa de uma origem.
fn campos(origem: &[Item], destino: &[Item], liga: &Liga) -> Option<Vec<(String, usize, Plano)>> {
    destino
        .iter()
        .map(|d| {
            let i = origem.iter().position(|o| liga(o.no, d.no))?;
            let p = plano(origem[i].tipo.as_ref()?, d.tipo.as_ref()?, liga)?;
            Some((d.nome.clone(), i, p))
        })
        .collect()
}

/// Cada caso que a origem pode produzir precisa de um destino.
fn casos<'a>(origem: &'a [Item], destino: &'a [Item], liga: &Liga) -> Option<Vec<(&'a Item, &'a Item)>> {
    origem.iter().map(|o| destino.iter().find(|d| liga(o.no, d.no)).map(|d| (o, d))).collect()
}

/// Conteúdo de um caso: o destino que tem conteúdo exige um na origem.
fn conteudo(origem: &Item, destino: &Item, liga: &Liga) -> Option<Option<Box<Plano>>> {
    match (&origem.tipo, &destino.tipo) {
        (Some(o), Some(d)) => Some(Some(Box::new(plano(o, d, liga)?))),
        (None, Some(_)) => None,
        (_, None) => Some(None),
    }
}

fn nomes(origem: &[Item], destino: &[Item], liga: &Liga) -> Option<BTreeMap<String, String>> {
    Some(casos(origem, destino, liga)?.into_iter().map(|(o, d)| (o.nome.clone(), d.nome.clone())).collect())
}

fn alarga(de: &str, para: &str) -> bool {
    let maiores: &[&str] = match de {
        "u8" => &["u16", "u32", "u64", "s16", "s32", "s64"],
        "u16" => &["u32", "u64", "s32", "s64"],
        "u32" => &["u64", "s64"],
        "s8" => &["s16", "s32", "s64"],
        "s16" => &["s32", "s64"],
        "s32" => &["s64"],
        "f32" => &["f64"],
        _ => &[],
    };
    maiores.contains(&para)
}

fn plano(origem: &Tipo, destino: &Tipo, liga: &Liga) -> Option<Plano> {
    Some(match (&origem.forma, &destino.forma) {
        (Forma::Simples(a), Forma::Simples(b)) if a == b => Plano::Igual,
        (Forma::Simples(a), Forma::Simples(b)) if alarga(a, b) => Plano::Alargar(b),
        (Forma::Lista(a), Forma::Lista(b)) => Plano::Lista(Box::new(plano(a, b, liga)?)),
        (Forma::Opcao(a), Forma::Opcao(b)) => Plano::Opcao(Box::new(plano(a, b, liga)?)),
        (Forma::Tupla(a), Forma::Tupla(b)) => Plano::Tupla(
            b.iter()
                .map(|d| {
                    let i = a.iter().position(|o| liga(o.no, d.no))?;
                    Some((i, plano(&a[i], d, liga)?))
                })
                .collect::<Option<_>>()?,
        ),
        (Forma::Registro(a), Forma::Registro(b)) => Plano::Registro(campos(a, b, liga)?),
        (Forma::Variante(a), Forma::Variante(b)) => Plano::Variante(
            casos(a, b, liga)?
                .into_iter()
                .map(|(o, d)| Some((o.nome.clone(), (d.nome.clone(), conteudo(o, d, liga)?))))
                .collect::<Option<_>>()?,
        ),
        (Forma::Enumeracao(a), Forma::Enumeracao(b)) => Plano::Enumeracao(nomes(a, b, liga)?),
        (Forma::Bandeiras(a), Forma::Bandeiras(b)) => Plano::Bandeiras(nomes(a, b, liga)?),
        // ok continua ok e err continua err: o significado não troca.
        (Forma::Resultado(a), Forma::Resultado(b)) => {
            Plano::Resultado(conteudo(&a[0], &b[0], liga)?, conteudo(&a[1], &b[1], liga)?)
        }
        _ => return None,
    })
}

fn estranho(v: &Val) -> anyhow::Error {
    anyhow!("valor fora da forma esperada pelo adaptador: {v:?}")
}

fn caixa(p: &Option<Box<Plano>>, v: &Option<Box<Val>>) -> Result<Option<Box<Val>>> {
    match (p, v) {
        (Some(p), Some(v)) => Ok(Some(Box::new(converter(p, v)?))),
        (Some(_), None) => bail!("falta o conteúdo de um caso"),
        (None, _) => Ok(None),
    }
}

fn numero(v: &Val, alvo: &str) -> Result<Val> {
    if let Val::Float32(f) = v {
        return Ok(Val::Float64(f64::from(*f)));
    }
    let n: i128 = match v {
        Val::U8(n) => (*n).into(),
        Val::U16(n) => (*n).into(),
        Val::U32(n) => (*n).into(),
        Val::S8(n) => (*n).into(),
        Val::S16(n) => (*n).into(),
        Val::S32(n) => (*n).into(),
        _ => return Err(estranho(v)),
    };
    Ok(match alvo {
        "u16" => Val::U16(n.try_into()?),
        "u32" => Val::U32(n.try_into()?),
        "u64" => Val::U64(n.try_into()?),
        "s16" => Val::S16(n.try_into()?),
        "s32" => Val::S32(n.try_into()?),
        "s64" => Val::S64(n.try_into()?),
        _ => bail!("alargamento desconhecido para {alvo}"),
    })
}

pub fn converter(p: &Plano, v: &Val) -> Result<Val> {
    let nome = |m: &BTreeMap<String, String>, n: &str| m.get(n).cloned().ok_or_else(|| anyhow!("caso sem destino: {n}"));
    Ok(match (p, v) {
        (Plano::Igual, v) => v.clone(),
        (Plano::Alargar(alvo), v) => numero(v, alvo)?,
        (Plano::Lista(p), Val::List(l)) => Val::List(l.iter().map(|v| converter(p, v)).collect::<Result<_>>()?),
        (Plano::Opcao(p), Val::Option(o)) => {
            Val::Option(o.as_ref().map(|v| converter(p, v).map(Box::new)).transpose()?)
        }
        (Plano::Tupla(ps), Val::Tuple(t)) => {
            Val::Tuple(ps.iter().map(|(i, p)| converter(p, &t[*i])).collect::<Result<_>>()?)
        }
        (Plano::Registro(ps), Val::Record(r)) => Val::Record(
            ps.iter().map(|(n, i, p)| Ok((n.clone(), converter(p, &r[*i].1)?))).collect::<Result<_>>()?,
        ),
        (Plano::Variante(m), Val::Variant(caso, c)) => {
            let (destino, p) = m.get(caso).ok_or_else(|| anyhow!("caso sem destino: {caso}"))?;
            Val::Variant(destino.clone(), caixa(p, c)?)
        }
        (Plano::Enumeracao(m), Val::Enum(c)) => Val::Enum(nome(m, c)?),
        (Plano::Bandeiras(m), Val::Flags(f)) => Val::Flags(f.iter().map(|c| nome(m, c)).collect::<Result<_>>()?),
        (Plano::Resultado(ok, _), Val::Result(Ok(c))) => Val::Result(Ok(caixa(ok, c)?)),
        (Plano::Resultado(_, err), Val::Result(Err(c))) => Val::Result(Err(caixa(err, c)?)),
        (_, v) => return Err(estranho(v)),
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::forma::{Df, Dt};
    use crate::primitivo::{no_nivel, TAU};

    fn s(n: &'static str) -> Dt {
        Dt::Simples(n)
    }

    fn uma(nome: &str, entrada: Dt, saida: Dt) -> Interface {
        Interface::nova(vec![Df { nome: nome.into(), params: vec![("p".into(), entrada)], resultado: Some(saida) }])
    }

    fn registro(campos: &[(&str, Dt)]) -> Dt {
        Dt::Registro(campos.iter().map(|(n, t)| (n.to_string(), t.clone())).collect())
    }

    fn enumeracao(casos: &[&str]) -> Dt {
        Dt::Enumeracao(casos.iter().map(|c| c.to_string()).collect())
    }

    #[test]
    fn reordena_renomeia_e_descarta() {
        let encaixe = uma("f", registro(&[("numero", s("u32")), ("texto", s("string"))]), s("bool"));
        let ocupante =
            uma("f", registro(&[("texto", s("string")), ("extra", s("bool")), ("numero", s("u64"))]), s("bool"));
        // Pedido: o ocupante exige "extra", que o encaixe não tem como dar.
        let m = no_nivel(&encaixe.grafo, &ocupante.grafo, 2, 0.0).unwrap();
        assert!(adaptar(&encaixe, &ocupante, &m.mapa).is_none());

        let ocupante = uma("f", registro(&[("texto", s("string")), ("numero", s("u64"))]), s("bool"));
        let m = no_nivel(&encaixe.grafo, &ocupante.grafo, 1, 0.0).unwrap();
        let p = adaptar(&encaixe, &ocupante, &m.mapa).unwrap();
        let (i, p) = &p["f"].params[0];
        assert_eq!(*i, 0);
        let pedido = Val::Record(vec![("numero".into(), Val::U32(7)), ("texto".into(), Val::String("a".into()))]);
        assert_eq!(
            converter(p, &pedido).unwrap(),
            Val::Record(vec![("texto".into(), Val::String("a".into())), ("numero".into(), Val::U64(7))])
        );
    }

    #[test]
    fn caso_sem_destino_nao_fecha() {
        let encaixe = uma("f", s("u32"), enumeracao(&["sim", "nao"]));
        let ocupante = uma("f", s("u32"), enumeracao(&["sim", "nao", "talvez"]));
        for n in 0..4 {
            if let Some(m) = no_nivel(&encaixe.grafo, &ocupante.grafo, n, TAU) {
                assert!(adaptar(&encaixe, &ocupante, &m.mapa).is_none(), "nível {n}");
            }
        }
    }

    #[test]
    fn estreitar_numero_nao_fecha() {
        let encaixe = uma("f", s("u64"), s("bool"));
        let ocupante = uma("f", s("u32"), s("bool"));
        let m = no_nivel(&encaixe.grafo, &ocupante.grafo, 2, TAU).unwrap();
        assert!(adaptar(&encaixe, &ocupante, &m.mapa).is_none());
    }
}
