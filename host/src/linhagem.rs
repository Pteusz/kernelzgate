//! Linhagem: manifesto assinado ao lado do `.wasm`, e quem é dono de quais
//! dados. O estado é todo derivado dos eventos `linhagem` e `ensaio` do log.

use std::collections::BTreeMap;

use anyhow::Result;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::base::{Base, HOST};

/// Evento que funda uma linhagem.
pub const FUNDACAO: &str = "linhagem";
/// Evento de uma versão seguinte, com o resultado do ensaio.
pub const ENSAIO: &str = "ensaio";

/// `<nome>.linhagem.json`, ao lado de `<nome>.wasm`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifesto {
    pub linhagem: String,
    pub hash: String,
    pub anterior: Option<String>,
    /// ed25519, em hexadecimal.
    pub chave_publica: String,
    /// Sobre `Manifesto::mensagem`, em hexadecimal.
    pub assinatura: String,
}

impl Manifesto {
    /// O que se assina: `linhagem|hash|anterior`, com `null` sem anterior.
    pub fn mensagem(linhagem: &str, hash: &str, anterior: Option<&str>) -> String {
        format!("{linhagem}|{hash}|{}", anterior.unwrap_or("null"))
    }

    /// Lê e confere o manifesto da unidade de hash dado. O erro é o motivo.
    pub fn conferir(bytes: &[u8], hash: &str) -> Result<Manifesto, String> {
        let mut m: Manifesto = serde_json::from_slice(bytes).map_err(|e| format!("manifesto ilegível: {e}"))?;
        if m.linhagem.is_empty() || m.linhagem.contains('|') {
            return Err("id de linhagem vazio ou com `|`".into());
        }
        if m.hash != hash {
            return Err("o hash do manifesto não é o do arquivo".into());
        }
        let chave = hexa::<32>(&m.chave_publica)
            .and_then(|b| VerifyingKey::from_bytes(&b).ok())
            .ok_or("chave pública inválida")?;
        let assinatura = Signature::from_bytes(&hexa::<64>(&m.assinatura).ok_or("assinatura inválida")?);
        let mensagem = Manifesto::mensagem(&m.linhagem, &m.hash, m.anterior.as_deref());
        chave
            .verify_strict(mensagem.as_bytes(), &assinatura)
            .map_err(|_| "assinatura não confere")?;
        // Uma só grafia por chave, para comparar entre versões.
        m.chave_publica.make_ascii_lowercase();
        Ok(m)
    }
}

fn hexa<const N: usize>(texto: &str) -> Option<[u8; N]> {
    if texto.len() != 2 * N || !texto.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut saida = [0; N];
    for (i, s) in saida.iter_mut().enumerate() {
        *s = u8::from_str_radix(&texto[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(saida)
}

/// Valor dos eventos `linhagem` e `ensaio`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Registro {
    pub linhagem: String,
    pub hash: String,
    pub anterior: Option<String>,
    pub chave_publica: String,
    pub herdou: bool,
    /// Por que não herdou.
    pub motivo: Option<String>,
}

impl Registro {
    pub fn novo(m: &Manifesto, herdou: bool, motivo: Option<String>) -> Registro {
        Registro {
            linhagem: m.linhagem.clone(),
            hash: m.hash.clone(),
            anterior: m.anterior.clone(),
            chave_publica: m.chave_publica.clone(),
            herdou,
            motivo,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Membro {
    pub linhagem: String,
    pub chave_publica: String,
    /// Dono, na base, dos dados que esta versão lê.
    pub dados: String,
    /// Por que não herdou da anterior.
    pub motivo: Option<String>,
}

/// O que fazer com um manifesto conferido.
#[derive(Debug, PartialEq)]
pub enum Juizo {
    /// A unidade já é membro: a decisão não muda.
    Membro,
    Fundar,
    Ensaiar,
    /// A anterior ainda não é membro: olha de novo depois.
    Pendente,
    /// A anterior já passou os dados adiante.
    Sucedida,
    /// Fica sem linhagem.
    Invalido(&'static str),
}

#[derive(Clone, Debug, Default)]
pub struct Linhagens {
    lido_ate: u64,
    pub membros: BTreeMap<String, Membro>,
    /// Por dono de dados: a única versão que ainda grava ali.
    escritor: BTreeMap<String, String>,
}

impl Linhagens {
    /// Lê os eventos que ainda não viu.
    pub fn atualizar(&mut self, base: &Base) -> Result<()> {
        for e in base.desde(self.lido_ate)? {
            if e.dono == HOST && (e.chave == FUNDACAO || e.chave == ENSAIO) {
                self.aplicar(&serde_json::from_slice(&e.valor)?);
            }
            self.lido_ate = e.seq;
        }
        Ok(())
    }

    pub fn aplicar(&mut self, r: &Registro) {
        let herdados = r.anterior.as_ref().filter(|_| r.herdou);
        let dados = herdados.map_or(r.hash.as_str(), |a| self.dados(a)).to_string();
        self.escritor.insert(dados.clone(), r.hash.clone());
        let membro = Membro {
            linhagem: r.linhagem.clone(),
            chave_publica: r.chave_publica.clone(),
            dados,
            motivo: r.motivo.clone(),
        };
        self.membros.insert(r.hash.clone(), membro);
    }

    /// Dono, na base, das chaves que a unidade enxerga.
    pub fn dados<'a>(&'a self, hash: &'a str) -> &'a str {
        self.membros.get(hash).map_or(hash, |m| m.dados.as_str())
    }

    /// Falso para uma versão que já foi sucedida.
    pub fn grava(&self, hash: &str) -> bool {
        self.escritor.get(self.dados(hash)).is_none_or(|e| e == hash)
    }

    pub fn julgar(&self, m: &Manifesto) -> Juizo {
        if self.membros.contains_key(&m.hash) {
            return Juizo::Membro;
        }
        let Some(anterior) = &m.anterior else {
            return if self.membros.values().any(|x| x.linhagem == m.linhagem) {
                Juizo::Invalido("a linhagem já foi fundada")
            } else {
                Juizo::Fundar
            };
        };
        let Some(a) = self.membros.get(anterior) else { return Juizo::Pendente };
        if a.linhagem != m.linhagem {
            Juizo::Invalido("a anterior é de outra linhagem")
        } else if a.chave_publica != m.chave_publica {
            Juizo::Invalido("assinado com outra chave")
        } else if !self.grava(anterior) {
            Juizo::Sucedida
        } else {
            Juizo::Ensaiar
        }
    }
}
