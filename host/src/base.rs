//! Base: log só-insert, um dono por chave. Nada derivado é gravado.

use std::path::Path;

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};

/// Dono dos eventos do próprio host (unidades têm como dono o próprio hash).
pub const HOST: &str = "host";
pub const TAMANHO_CHAVE: usize = 256;
pub const TAMANHO_VALOR: usize = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evento {
    pub seq: u64,
    pub lamport: u64,
    pub instancia: String,
    pub dono: String,
    pub chave: String,
    pub versao: u64,
    pub valor: Vec<u8>,
    pub origem: u64,
}

pub struct Base {
    db: Connection,
    instancia: String,
}

const ESQUEMA: &str = "
CREATE TABLE IF NOT EXISTS eventos (
  seq INTEGER PRIMARY KEY,
  lamport INTEGER NOT NULL,
  instancia TEXT NOT NULL,
  dono TEXT NOT NULL,
  chave TEXT NOT NULL,
  versao INTEGER NOT NULL,
  valor BLOB NOT NULL,
  origem INTEGER NOT NULL,
  UNIQUE (dono, chave, versao)
);
CREATE TRIGGER IF NOT EXISTS so_insert_u BEFORE UPDATE ON eventos
  BEGIN SELECT RAISE(ABORT, 'base so-insert'); END;
CREATE TRIGGER IF NOT EXISTS so_insert_d BEFORE DELETE ON eventos
  BEGIN SELECT RAISE(ABORT, 'base so-insert'); END;
";

impl Base {
    pub fn abrir(arquivo: &Path, instancia: &str) -> Result<Base> {
        let db = Connection::open(arquivo)?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
        Self::preparar(db, instancia)
    }

    pub fn em_memoria(instancia: &str) -> Result<Base> {
        Self::preparar(Connection::open_in_memory()?, instancia)
    }

    fn preparar(db: Connection, instancia: &str) -> Result<Base> {
        db.execute_batch(ESQUEMA)?;
        Ok(Base { db, instancia: instancia.to_string() })
    }

    pub fn instancia(&self) -> &str {
        &self.instancia
    }

    /// Acrescenta um evento. `origem` 0 significa "o próprio evento".
    pub fn inserir(&self, dono: &str, chave: &str, valor: &[u8], origem: u64) -> Result<Evento> {
        let (seq, lamport): (i64, i64) = self.db.query_row(
            "SELECT COALESCE(MAX(seq),0)+1, COALESCE(MAX(lamport),0)+1 FROM eventos",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let versao: i64 = self.db.query_row(
            "SELECT COALESCE(MAX(versao),0)+1 FROM eventos WHERE dono=?1 AND chave=?2",
            params![dono, chave],
            |r| r.get(0),
        )?;
        let origem = if origem == 0 { seq as u64 } else { origem };
        self.db.execute(
            "INSERT INTO eventos VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![seq, lamport, self.instancia, dono, chave, versao, valor, origem as i64],
        )?;
        Ok(Evento {
            seq: seq as u64,
            lamport: lamport as u64,
            instancia: self.instancia.clone(),
            dono: dono.to_string(),
            chave: chave.to_string(),
            versao: versao as u64,
            valor: valor.to_vec(),
            origem,
        })
    }

    pub fn ler(&self, dono: &str, chave: &str) -> Result<Option<Vec<u8>>> {
        Ok(self
            .db
            .query_row(
                "SELECT valor FROM eventos WHERE dono=?1 AND chave=?2 ORDER BY versao DESC LIMIT 1",
                params![dono, chave],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// A versão mais recente de cada chave do dono, em ordem de chave.
    pub fn retrato(&self, dono: &str) -> Result<Vec<(String, Vec<u8>)>> {
        let mut q = self.db.prepare(
            "SELECT chave, valor FROM eventos AS e WHERE dono=?1 AND versao=
             (SELECT MAX(versao) FROM eventos WHERE dono=?1 AND chave=e.chave) ORDER BY chave",
        )?;
        let linhas = q.query_map(params![dono], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(linhas.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Eventos com seq <= `ate`, em ordem.
    pub fn eventos(&self, ate: u64) -> Result<Vec<Evento>> {
        self.entre(0, ate)
    }

    /// Eventos com seq > `depois`, em ordem.
    pub fn desde(&self, depois: u64) -> Result<Vec<Evento>> {
        self.entre(depois, u64::MAX)
    }

    fn entre(&self, depois: u64, ate: u64) -> Result<Vec<Evento>> {
        let mut q = self.db.prepare(
            "SELECT seq,lamport,instancia,dono,chave,versao,valor,origem FROM eventos WHERE seq>?1 AND seq<=?2 ORDER BY seq",
        )?;
        let limite = |n: u64| n.min(i64::MAX as u64) as i64;
        let linhas = q.query_map(params![limite(depois), limite(ate)], |r| {
            Ok(Evento {
                seq: r.get::<_, i64>(0)? as u64,
                lamport: r.get::<_, i64>(1)? as u64,
                instancia: r.get(2)?,
                dono: r.get(3)?,
                chave: r.get(4)?,
                versao: r.get::<_, i64>(5)? as u64,
                valor: r.get(6)?,
                origem: r.get::<_, i64>(7)? as u64,
            })
        })?;
        Ok(linhas.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}
