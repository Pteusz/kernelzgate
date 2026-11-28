//! Verificador e confirmador: encaixes do próprio host, ocupados por unidades.
//! Quem julga tem orçamento próprio e não pede efeitos.

use std::sync::Arc;

use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use wasmtime::component::Val;

use crate::chamada::{chamar, Mundo};
use crate::encaixe::Ligacao;
use crate::nucleo::{carimbar, Carimbo};

pub const VERIFICAR: &str = "kernelzgate:nucleo/verificar@0.1.0";
pub const CONFIRMAR: &str = "kernelzgate:nucleo/confirmar@0.1.0";

/// Ocupante de um encaixe do host: a unidade ligada e a interface dela.
pub type Ocupante = (Arc<Ligacao>, String);

#[derive(Default)]
pub struct Juizes {
    pub verificador: Option<Ocupante>,
    pub confirmador: Option<Ocupante>,
}

/// Motivos vindos de unidade entram no log com este tamanho no máximo.
const MOTIVO_MAXIMO: usize = 200;

/// Chama o juiz e carimba a passagem dele. `None` = o juiz quebrou.
async fn consultar(
    mundo: &Arc<Mundo>,
    ocupante: &Ocupante,
    encaixe: &str,
    funcao: &str,
    args: Vec<Val>,
    origem: u64,
) -> Result<Option<Val>> {
    let (ligacao, interface) = ocupante;
    let c = chamar(
        mundo.clone(),
        ligacao.clone(),
        interface.clone(),
        funcao.into(),
        args,
        1,
        origem,
        mundo.limites.combustivel,
        true,
    )
    .await;
    let (valor, resultado) = match c.resultado {
        Ok(v) => (v.into_iter().next(), "ok".to_string()),
        Err(m) => (None, format!("quebra:{m}")),
    };
    let carimbo = Carimbo {
        encaixe: encaixe.into(),
        consumidor: None,
        ocupante: Some(ligacao.unidade.hash.clone()),
        combustivel_usado: c.combustivel_usado,
        folga: 1.0,
        resultado,
    };
    carimbar(&mundo.diario, &carimbo, origem)?;
    Ok(valor)
}

/// `Ok(folga)` ou o motivo da rejeição. Sem verificador (ou se ele quebra), folga 1.
pub async fn verificar(
    mundo: &Arc<Mundo>,
    encaixe: &str,
    entrada: &[u8],
    saida: &[u8],
    origem: u64,
) -> Result<Result<f32, String>> {
    let Some(ocupante) = &mundo.juizes.verificador else { return Ok(Ok(1.0)) };
    let args = vec![Val::String(encaixe.into()), bytes(entrada), bytes(saida)];
    let veredito = consultar(mundo, ocupante, VERIFICAR, "verificar", args, origem).await?;
    Ok(match veredito {
        None => Ok(1.0),
        Some(Val::Variant(caso, Some(v))) => match (caso.as_str(), *v) {
            ("folga", Val::Float32(f)) => Ok(if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) }),
            ("quebra", Val::String(m)) => Err(format!("verificador: {}", m.chars().take(MOTIVO_MAXIMO).collect::<String>())),
            _ => return Err(anyhow!("veredito malformado")),
        },
        Some(_) => return Err(anyhow!("veredito malformado")),
    })
}

/// `None` = não há confirmador. Quebra do confirmador conta como não.
pub async fn confirmar(
    mundo: &Arc<Mundo>,
    tipo: &str,
    reversivel: bool,
    carga: &[u8],
    origem: u64,
) -> Result<Option<bool>> {
    let Some(ocupante) = &mundo.juizes.confirmador else {
        let carimbo = Carimbo {
            encaixe: CONFIRMAR.into(),
            consumidor: None,
            ocupante: None,
            combustivel_usado: 0,
            folga: 0.0,
            resultado: "nao-ligado".into(),
        };
        carimbar(&mundo.diario, &carimbo, origem)?;
        return Ok(None);
    };
    let pedido = Val::Record(vec![
        ("tipo".into(), Val::String(tipo.into())),
        ("reversivel".into(), Val::Bool(reversivel)),
        ("carga".into(), bytes(carga)),
    ]);
    let v = consultar(mundo, ocupante, CONFIRMAR, "confirmar", vec![pedido], origem).await?;
    Ok(Some(matches!(v, Some(Val::Bool(true)))))
}

pub fn bytes(b: &[u8]) -> Val {
    Val::List(b.iter().map(|b| Val::U8(*b)).collect())
}

/// Valores de um encaixe entre unidades, como o verificador os recebe: JSON.
pub fn em_json(valores: &[Val]) -> Vec<u8> {
    Value::Array(valores.iter().map(valor).collect()).to_string().into_bytes()
}

fn valor(v: &Val) -> Value {
    let talvez = |v: &Option<Box<Val>>| v.as_deref().map_or(Value::Null, valor);
    match v {
        Val::Bool(b) => json!(b),
        Val::S8(n) => json!(n),
        Val::U8(n) => json!(n),
        Val::S16(n) => json!(n),
        Val::U16(n) => json!(n),
        Val::S32(n) => json!(n),
        Val::U32(n) => json!(n),
        Val::S64(n) => json!(n),
        Val::U64(n) => json!(n),
        Val::Float32(n) => json!(n),
        Val::Float64(n) => json!(n),
        Val::Char(c) => json!(c),
        Val::String(s) => json!(s),
        Val::List(l) | Val::Tuple(l) => Value::Array(l.iter().map(valor).collect()),
        Val::Record(c) => Value::Object(c.iter().map(|(n, v)| (n.clone(), valor(v))).collect()),
        Val::Variant(caso, v) => json!({ caso: talvez(v) }),
        Val::Enum(caso) => json!(caso),
        Val::Option(v) => talvez(v),
        Val::Result(Ok(v)) => json!({ "ok": talvez(v) }),
        Val::Result(Err(v)) => json!({ "err": talvez(v) }),
        Val::Flags(f) => json!(f),
        _ => Value::Null,
    }
}
