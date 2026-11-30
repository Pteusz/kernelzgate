//! Borda HTTP: `POST /entrada/<instancia>` e `GET /saude`. Só em 127.0.0.1.
//! Cada instância tem a sua fila e a sua linha de execução: uma entrada por vez,
//! e nenhuma espera pela outra.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use tiny_http::{Method, Request, Response, Server};

use crate::instancia::{nome_de, Instancia};
use crate::motor::Motor;
use crate::nucleo::{Entrada, Saida};

pub const CARGA_MAXIMA: usize = 256 << 10;

pub struct Servidor {
    http: Server,
    filas: BTreeMap<String, Fila>,
}

struct Fila {
    pedidos: Sender<Request>,
    /// Marcada pela linha da instância: `/saude` não espera pela fila.
    aberta: Arc<AtomicBool>,
}

impl Servidor {
    /// `porta` 0 = escolhida pelo sistema. Uma instância que não abre não
    /// impede as outras: é tentada de novo a cada pedido para ela.
    pub fn novo(motor: Motor, pastas: &[PathBuf], porta: u16) -> Result<Servidor> {
        let mut filas = BTreeMap::new();
        for pasta in pastas {
            let nome = nome_de(pasta)?;
            if filas.contains_key(&nome) {
                bail!("duas instâncias chamadas {nome}");
            }
            let instancia = abrir(&motor, pasta);
            let aberta = Arc::new(AtomicBool::new(instancia.is_some()));
            let (fila, pedidos) = channel();
            let (motor, pasta, marca) = (motor.clone(), pasta.clone(), aberta.clone());
            std::thread::Builder::new()
                .name(nome.clone())
                .spawn(move || trabalhar(motor, &pasta, instancia, &marca, pedidos))?;
            filas.insert(nome, Fila { pedidos: fila, aberta });
        }
        let http = Server::http(("127.0.0.1", porta)).map_err(|e| anyhow::anyhow!("porta {porta}: {e}"))?;
        Ok(Servidor { http, filas })
    }

    pub fn porta(&self) -> Result<u16> {
        Ok(self.http.server_addr().to_ip().context("sem endereço IP")?.port())
    }

    pub fn atender(&mut self) -> Result<()> {
        loop {
            let pedido = self.http.recv()?;
            if pedido.url() == "/saude" && *pedido.method() == Method::Get {
                responder(pedido, self.saude());
                continue;
            }
            let nome = pedido.url().strip_prefix("/entrada/");
            let fila = nome.and_then(|n| self.filas.get(n));
            let (Some(fila), Method::Post) = (fila, pedido.method()) else {
                responder(pedido, texto(404, "use POST /entrada/<instancia>"));
                continue;
            };
            if let Err(parada) = fila.pedidos.send(pedido) {
                responder(parada.0, texto(500, "instância parada"));
            }
        }
    }

    /// Sempre 200 enquanto o processo atende; diz quais instâncias abriram.
    fn saude(&self) -> (u16, Vec<u8>) {
        let abertas: Vec<&String> =
            self.filas.iter().filter(|(_, f)| f.aberta.load(Ordering::Relaxed)).map(|(n, _)| n).collect();
        (200, serde_json::json!({ "instancias": abertas }).to_string().into_bytes())
    }
}

fn texto(status: u16, t: &str) -> (u16, Vec<u8>) {
    (status, t.as_bytes().to_vec())
}

fn responder(pedido: Request, (status, corpo): (u16, Vec<u8>)) {
    // Quem desistiu de esperar não derruba o servidor.
    let _ = pedido.respond(Response::from_data(corpo).with_status_code(status));
}

fn abrir(motor: &Motor, pasta: &Path) -> Option<Instancia> {
    Instancia::abrir(motor.clone(), pasta)
        .map_err(|e| eprintln!("{}: {e:#}", pasta.display()))
        .ok()
}

fn trabalhar(
    motor: Motor,
    pasta: &Path,
    mut aberta: Option<Instancia>,
    marca: &AtomicBool,
    pedidos: Receiver<Request>,
) {
    for mut pedido in pedidos {
        if aberta.is_none() {
            aberta = abrir(&motor, pasta);
            marca.store(aberta.is_some(), Ordering::Relaxed);
        }
        let resposta = match &mut aberta {
            Some(instancia) => atender_um(instancia, &mut pedido),
            None => texto(500, "instância indisponível"),
        };
        responder(pedido, resposta);
    }
}

fn atender_um(instancia: &mut Instancia, pedido: &mut Request) -> (u16, Vec<u8>) {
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
