//! Borda HTTP: `POST /entrada/<instancia>`. Só em 127.0.0.1, uma entrada por vez.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use tiny_http::{Method, Request, Response, Server};

use crate::instancia::Instancia;
use crate::motor::Motor;
use crate::nucleo::{Entrada, Saida};

pub const CARGA_MAXIMA: usize = 256 << 10;

pub struct Servidor {
    http: Server,
    instancias: BTreeMap<String, Instancia>,
}

impl Servidor {
    /// `porta` 0 = escolhida pelo sistema.
    pub fn novo(motor: Motor, pastas: &[PathBuf], porta: u16) -> Result<Servidor> {
        let mut instancias = BTreeMap::new();
        for pasta in pastas {
            let i = Instancia::abrir(motor.clone(), pasta)?;
            let nome = i.nome.clone();
            if instancias.insert(nome.clone(), i).is_some() {
                bail!("duas instâncias chamadas {nome}");
            }
        }
        let http = Server::http(("127.0.0.1", porta)).map_err(|e| anyhow::anyhow!("porta {porta}: {e}"))?;
        Ok(Servidor { http, instancias })
    }

    pub fn porta(&self) -> Result<u16> {
        Ok(self.http.server_addr().to_ip().context("sem endereço IP")?.port())
    }

    pub fn atender(&mut self) -> Result<()> {
        loop {
            let mut pedido = self.http.recv()?;
            let (status, corpo) = self.responder(&mut pedido);
            // Quem desistiu de esperar não derruba o servidor.
            let _ = pedido.respond(Response::from_data(corpo).with_status_code(status));
        }
    }

    fn responder(&mut self, pedido: &mut Request) -> (u16, Vec<u8>) {
        let texto = |s: u16, t: &str| (s, t.as_bytes().to_vec());
        let nome = pedido.url().strip_prefix("/entrada/").map(str::to_string);
        let instancia = nome.and_then(|n| self.instancias.get_mut(&n));
        let (Some(instancia), Method::Post) = (instancia, pedido.method()) else {
            return texto(404, "use POST /entrada/<instancia>");
        };
        let cabecalho = |nome: &'static str, padrao: &str| {
            let h = pedido.headers().iter().find(|h| h.field.equiv(nome));
            h.map_or_else(|| padrao.to_string(), |h| h.value.as_str().to_string())
        };
        let (emissor, tipo) = (cabecalho("x-emissor", "anonimo"), cabecalho("x-tipo", "geral"));
        let mut carga = Vec::new();
        if pedido.as_reader().take(CARGA_MAXIMA as u64 + 1).read_to_end(&mut carga).is_err() {
            return texto(400, "corpo ilegível");
        }
        if carga.len() > CARGA_MAXIMA {
            return texto(413, "corpo grande demais");
        }
        match instancia.entrada(&Entrada { emissor, tipo, carga }) {
            Ok((_, Saida::Ok(b))) => (200, b),
            Ok((_, Saida::Quebra(m))) => texto(502, &format!("quebra:{m}")),
            Ok((_, Saida::NaoLigado(m))) => texto(503, &m),
            Err(e) => {
                eprintln!("{}: {e:#}", instancia.nome);
                texto(500, "erro interno")
            }
        }
    }
}
