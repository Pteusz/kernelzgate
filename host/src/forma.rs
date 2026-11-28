//! Forma de uma interface: os tipos WIT e o grafo rotulado que o primitivo compara.

use anyhow::{bail, Result};
use wasmtime::component::types::{ComponentInstance, ComponentItem, Type};
use wasmtime::Engine;

use crate::primitivo::{Grafo, No};

/// Tipo como declarado, sem posição no grafo. Igualdade = tipos idênticos.
#[derive(Clone, Debug, PartialEq)]
pub enum Dt {
    Simples(&'static str),
    Lista(Box<Dt>),
    Opcao(Box<Dt>),
    Tupla(Vec<Dt>),
    Registro(Vec<(String, Dt)>),
    Variante(Vec<(String, Option<Dt>)>),
    Enumeracao(Vec<String>),
    Bandeiras(Vec<String>),
    Resultado(Option<Box<Dt>>, Option<Box<Dt>>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Df {
    pub nome: String,
    pub params: Vec<(String, Dt)>,
    pub resultado: Option<Dt>,
}

/// Tipo com o índice do seu nó no grafo.
#[derive(Clone, Debug)]
pub struct Tipo {
    pub no: usize,
    pub forma: Forma,
}

#[derive(Clone, Debug)]
pub enum Forma {
    Simples(&'static str),
    Lista(Box<Tipo>),
    Opcao(Box<Tipo>),
    Tupla(Vec<Tipo>),
    Registro(Vec<Item>),
    Variante(Vec<Item>),
    Enumeracao(Vec<Item>),
    Bandeiras(Vec<Item>),
    /// Sempre os dois casos, `ok` e `err`.
    Resultado(Vec<Item>),
}

/// Parâmetro, campo ou caso: nome, nó e (se houver) tipo.
#[derive(Clone, Debug)]
pub struct Item {
    pub nome: String,
    pub no: usize,
    pub tipo: Option<Tipo>,
}

#[derive(Clone, Debug)]
pub struct Funcao {
    pub nome: String,
    pub no: usize,
    pub params: Vec<Item>,
    pub resultado: Option<Tipo>,
}

#[derive(Clone, Debug)]
pub struct Interface {
    pub declarada: Vec<Df>,
    pub funcoes: Vec<Funcao>,
    pub grafo: Grafo,
}

#[derive(Default)]
struct Construtor {
    nos: Vec<(String, No)>,
    arestas: Vec<(String, String, String)>,
}

// Largura fixa: a ordem dos ids é a ordem de visita, então índice = visita.
fn id(i: usize) -> String {
    format!("{i:07}")
}

impl Construtor {
    fn no(&mut self, tipo: &str, valor: Option<String>, pai: Option<(usize, &str)>) -> usize {
        let i = self.nos.len();
        self.nos.push((id(i), No { tipo: tipo.into(), valor }));
        if let Some((p, relacao)) = pai {
            self.arestas.push((id(p), relacao.into(), id(i)));
        }
        i
    }

    fn tipo(&mut self, d: &Dt, valor: Option<String>, pai: usize, relacao: &str) -> Tipo {
        let rotulo = match d {
            Dt::Simples(n) => n,
            Dt::Lista(_) => "list",
            Dt::Opcao(_) => "option",
            Dt::Tupla(_) => "tuple",
            Dt::Registro(_) => "record",
            Dt::Variante(_) => "variant",
            Dt::Enumeracao(_) => "enum",
            Dt::Bandeiras(_) => "flags",
            Dt::Resultado(..) => "result",
        };
        let no = self.no(rotulo, valor, Some((pai, relacao)));
        let forma = match d {
            Dt::Simples(n) => Forma::Simples(n),
            Dt::Lista(t) => Forma::Lista(Box::new(self.tipo(t, None, no, "elemento"))),
            Dt::Opcao(t) => Forma::Opcao(Box::new(self.tipo(t, None, no, "elemento"))),
            Dt::Tupla(ts) => Forma::Tupla(
                ts.iter().enumerate().map(|(i, t)| self.tipo(t, Some(i.to_string()), no, "elemento")).collect(),
            ),
            Dt::Registro(cs) => {
                Forma::Registro(cs.iter().map(|(n, t)| self.item("campo", n, Some(t), no, "campo")).collect())
            }
            Dt::Variante(cs) => {
                Forma::Variante(cs.iter().map(|(n, t)| self.item("caso", n, t.as_ref(), no, "caso")).collect())
            }
            Dt::Enumeracao(cs) => {
                Forma::Enumeracao(cs.iter().map(|n| self.item("caso", n, None, no, "caso")).collect())
            }
            Dt::Bandeiras(cs) => {
                Forma::Bandeiras(cs.iter().map(|n| self.item("caso", n, None, no, "caso")).collect())
            }
            Dt::Resultado(ok, err) => Forma::Resultado(vec![
                self.item("caso", "ok", ok.as_deref(), no, "caso"),
                self.item("caso", "err", err.as_deref(), no, "caso"),
            ]),
        };
        Tipo { no, forma }
    }

    fn item(&mut self, rotulo: &str, nome: &str, t: Option<&Dt>, pai: usize, relacao: &str) -> Item {
        let no = self.no(rotulo, Some(nome.into()), Some((pai, relacao)));
        let tipo = t.map(|t| self.tipo(t, None, no, "elemento"));
        Item { nome: nome.into(), no, tipo }
    }
}

impl Interface {
    pub fn nova(declarada: Vec<Df>) -> Interface {
        let mut c = Construtor::default();
        let raiz = c.no("interface", None, None);
        let funcoes = declarada
            .iter()
            .map(|f| {
                let no = c.no("funcao", Some(f.nome.clone()), Some((raiz, "campo")));
                let params = f.params.iter().map(|(n, t)| c.item("parametro", n, Some(t), no, "parametro")).collect();
                let resultado = f.resultado.as_ref().map(|t| c.tipo(t, None, no, "retorno"));
                Funcao { nome: f.nome.clone(), no, params, resultado }
            })
            .collect();
        Interface { declarada, funcoes, grafo: Grafo::novo(c.nos, c.arestas) }
    }

    /// Lê uma instância importada ou exportada. `None` = não tem funções.
    pub fn ler(engine: &Engine, instancia: &ComponentInstance) -> Result<Option<Interface>> {
        let mut funcoes = Vec::new();
        for (nome, externo) in instancia.exports(engine) {
            let ComponentItem::ComponentFunc(f) = externo.ty else { continue };
            // A entrada é síncrona, e uma tarefa síncrona não pode esperar um encaixe assíncrono.
            if f.async_() {
                bail!("função assíncrona em encaixe não é suportada no V1");
            }
            let params = f.params().map(|(n, t)| Ok((n.to_string(), declarar(&t)?))).collect::<Result<_>>()?;
            let resultado = f.results().next().map(|t| declarar(&t)).transpose()?;
            funcoes.push(Df { nome: nome.to_string(), params, resultado });
        }
        Ok((!funcoes.is_empty()).then(|| Interface::nova(funcoes)))
    }
}

fn caixa(t: Option<Type>) -> Result<Option<Box<Dt>>> {
    t.map(|t| declarar(&t).map(Box::new)).transpose()
}

fn declarar(t: &Type) -> Result<Dt> {
    Ok(match t {
        Type::Bool => Dt::Simples("bool"),
        Type::S8 => Dt::Simples("s8"),
        Type::U8 => Dt::Simples("u8"),
        Type::S16 => Dt::Simples("s16"),
        Type::U16 => Dt::Simples("u16"),
        Type::S32 => Dt::Simples("s32"),
        Type::U32 => Dt::Simples("u32"),
        Type::S64 => Dt::Simples("s64"),
        Type::U64 => Dt::Simples("u64"),
        Type::Float32 => Dt::Simples("f32"),
        Type::Float64 => Dt::Simples("f64"),
        Type::Char => Dt::Simples("char"),
        Type::String => Dt::Simples("string"),
        Type::List(l) => Dt::Lista(Box::new(declarar(&l.ty())?)),
        Type::Option(o) => Dt::Opcao(Box::new(declarar(&o.ty())?)),
        Type::Tuple(t) => Dt::Tupla(t.types().map(|t| declarar(&t)).collect::<Result<_>>()?),
        Type::Record(r) => Dt::Registro(
            r.fields().map(|c| Ok((c.name.to_string(), declarar(&c.ty)?))).collect::<Result<_>>()?,
        ),
        Type::Variant(v) => Dt::Variante(
            v.cases()
                .map(|c| Ok((c.name.to_string(), c.ty.map(|t| declarar(&t)).transpose()?)))
                .collect::<Result<_>>()?,
        ),
        Type::Enum(e) => Dt::Enumeracao(e.names().map(String::from).collect()),
        Type::Flags(f) => Dt::Bandeiras(f.names().map(String::from).collect()),
        Type::Result(r) => Dt::Resultado(caixa(r.ok())?, caixa(r.err())?),
        _ => bail!("tipo não suportado no V1"),
    })
}

fn bytes() -> Dt {
    Dt::Lista(Box::new(Dt::Simples("u8")))
}

fn funcao(nome: &str, params: Vec<(&str, Dt)>, resultado: Dt) -> Interface {
    let params = params.into_iter().map(|(n, t)| (n.to_string(), t)).collect();
    Interface::nova(vec![Df { nome: nome.into(), params, resultado: Some(resultado) }])
}

fn registro(campos: Vec<(&str, Dt)>) -> Dt {
    Dt::Registro(campos.into_iter().map(|(n, t)| (n.to_string(), t)).collect())
}

/// Forma que o host exige no encaixe de entrada.
pub fn tratar_entrada() -> Interface {
    let entrada = registro(vec![("emissor", Dt::Simples("string")), ("tipo", Dt::Simples("string")), ("carga", bytes())]);
    funcao("tratar", vec![("e", entrada)], bytes())
}

/// Forma do encaixe do verificador.
pub fn verificar() -> Interface {
    let veredito = Dt::Variante(vec![
        ("folga".into(), Some(Dt::Simples("f32"))),
        ("quebra".into(), Some(Dt::Simples("string"))),
    ]);
    funcao("verificar", vec![("encaixe", Dt::Simples("string")), ("entrada", bytes()), ("saida", bytes())], veredito)
}

/// Forma do encaixe do confirmador.
pub fn confirmar() -> Interface {
    let pedido = registro(vec![("tipo", Dt::Simples("string")), ("reversivel", Dt::Simples("bool")), ("carga", bytes())]);
    funcao("confirmar", vec![("p", pedido)], Dt::Simples("bool"))
}
