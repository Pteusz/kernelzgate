//! Instância = pasta com `unidades/` + base própria.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::base::Base;
use crate::linhagem::Manifesto;
use crate::membrana::{Efeitos, ARQUIVO_EXTERNO};
use crate::motor::Motor;
use crate::nucleo::{Entrada, Nucleo, Saida};
use crate::recorrencia::JANELA_PADRAO;
use crate::unidade::{self, Unidade};

pub const ARQUIVO_BASE: &str = "base.sqlite";
/// Cópia de cada unidade já usada, por hash: o replay não depende de `unidades/`.
pub const PASTA_OBJETOS: &str = "objetos";
/// Opcional.
pub const ARQUIVO_CONFIG: &str = "config.json";

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    janela: usize,
}

impl Default for Config {
    fn default() -> Config {
        Config { janela: JANELA_PADRAO }
    }
}

fn config(pasta: &Path) -> Result<Config> {
    let arquivo = pasta.join(ARQUIVO_CONFIG);
    if !arquivo.exists() {
        return Ok(Config::default());
    }
    let c: Config = serde_json::from_slice(&std::fs::read(&arquivo)?)
        .with_context(|| arquivo.display().to_string())?;
    if c.janela == 0 {
        bail!("{}: janela precisa ser maior que zero", arquivo.display());
    }
    Ok(c)
}

pub struct Instancia {
    pub nome: String,
    pub pasta: PathBuf,
    pub nucleo: Nucleo,
    compiladas: HashMap<String, Arc<Unidade>>,
    /// Arquivos em `unidades/` que não puderam ser carregados, com o motivo.
    pub ignoradas: BTreeMap<String, String>,
    /// Manifestos que não valem, com o motivo. A unidade roda sem linhagem.
    pub sem_linhagem: BTreeMap<String, String>,
}

pub fn nome_de(pasta: &Path) -> Result<String> {
    let p = pasta.canonicalize().with_context(|| format!("instância {}", pasta.display()))?;
    Ok(p.file_name().context("pasta sem nome")?.to_string_lossy().into_owned())
}

impl Instancia {
    pub fn abrir(motor: Motor, pasta: &Path) -> Result<Instancia> {
        let nome = nome_de(pasta)?;
        std::fs::create_dir_all(pasta.join("unidades"))?;
        std::fs::create_dir_all(pasta.join(PASTA_OBJETOS))?;
        let base = Base::abrir(&pasta.join(ARQUIVO_BASE), &nome)?;
        let mut i = Instancia {
            nome,
            pasta: pasta.to_path_buf(),
            nucleo: Nucleo::novo(motor, base, Efeitos::Reais(pasta.join(ARQUIVO_EXTERNO)))?,
            compiladas: HashMap::new(),
            ignoradas: BTreeMap::new(),
            sem_linhagem: BTreeMap::new(),
        };
        i.recarregar()?;
        Ok(i)
    }

    /// Relê `unidades/` e a configuração. Tudo muda sem reiniciar o host.
    pub fn recarregar(&mut self) -> Result<()> {
        self.nucleo.janela = config(&self.pasta)?.janela;
        let mut atuais = BTreeMap::new();
        self.ignoradas.clear();
        self.sem_linhagem.clear();
        let mut manifestos = BTreeMap::new();
        let mut arquivos = std::fs::read_dir(self.pasta.join("unidades"))?
            .map(|e| e.map(|e| e.path()))
            .collect::<std::io::Result<Vec<PathBuf>>>()?;
        arquivos.sort();
        for arquivo in arquivos.iter().filter(|a| a.extension().is_some_and(|e| e == "wasm")) {
            let bytes = std::fs::read(arquivo)?;
            let hash = unidade::hash(&bytes);
            let unidade = match self.compiladas.get(&hash) {
                Some(u) => u.clone(),
                None => match Unidade::carregar(&self.nucleo.motor, &bytes) {
                    Ok(u) => {
                        let objeto = self.pasta.join(PASTA_OBJETOS).join(format!("{hash}.wasm"));
                        if !objeto.exists() {
                            std::fs::write(objeto, &bytes)?;
                        }
                        let u = Arc::new(u);
                        self.compiladas.insert(hash.clone(), u.clone());
                        u
                    }
                    Err(e) => {
                        let nome = arquivo.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        self.ignoradas.insert(nome, e.to_string());
                        continue;
                    }
                },
            };
            let manifesto = arquivo.with_extension("linhagem.json");
            if manifesto.exists() {
                match Manifesto::conferir(&std::fs::read(&manifesto)?, &hash) {
                    Ok(m) => {
                        manifestos.insert(hash.clone(), m);
                    }
                    Err(motivo) => {
                        let nome = manifesto.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        self.sem_linhagem.insert(nome, motivo);
                    }
                }
            }
            atuais.insert(hash, unidade);
        }
        self.nucleo.unidades = atuais;
        self.nucleo.manifestos = manifestos;
        Ok(())
    }

    pub fn entrada(&mut self, entrada: &Entrada) -> Result<(u64, Saida)> {
        self.recarregar()?;
        self.nucleo.processar(entrada)
    }
}
