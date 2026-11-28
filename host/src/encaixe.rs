//! Resolução de encaixe: quem ocupa cada import, por saliência. Só estrutura:
//! nada aqui olha para o nome de uma unidade ou de um arquivo.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::adaptador::{self, PlanoInterface};
use crate::forma::Interface;
use crate::placar::{Placar, Posto};
use crate::primitivo::{no_nivel, NIVEIS, TAU};
use crate::unidade::Unidade;

/// Como um export atende um encaixe.
#[derive(Debug)]
pub struct Fecho {
    pub nivel: u8,
    pub folga: f64,
    pub plano: PlanoInterface,
}

/// Do nível mais concreto ao mais abstrato: similaridade ≥ 0,8 e todo campo
/// exigido com origem.
pub fn fechar(encaixe: &Interface, ocupante: &Interface) -> Option<Fecho> {
    if encaixe.declarada == ocupante.declarada {
        return Some(Fecho { nivel: 0, folga: 1.0, plano: adaptador::identidade(encaixe) });
    }
    NIVEIS.iter().find_map(|n| {
        let c = no_nivel(&encaixe.grafo, &ocupante.grafo, *n, TAU)?;
        let plano = adaptador::adaptar(encaixe, ocupante, &c.mapa)?;
        Some(Fecho { nivel: *n, folga: c.folga, plano })
    })
}

/// Uma unidade com todos os seus encaixes ligados.
pub struct Ligacao {
    pub unidade: Arc<Unidade>,
    /// Por nome do import.
    pub elos: BTreeMap<String, Elo>,
    /// Latente neste posto, tentada porque não há outra: meio combustível.
    pub ultimo_recurso: bool,
}

pub struct Elo {
    pub alvo: Arc<Ligacao>,
    /// Nome do export do alvo que ocupa o encaixe.
    pub interface: String,
    pub fecho: Arc<Fecho>,
}

/// Correspondências já calculadas: (quem pede, import, quem dá, export).
#[derive(Default)]
pub struct Cache(HashMap<(String, String, String, String), Option<Arc<Fecho>>>);

struct Candidato<'a> {
    unidade: &'a Arc<Unidade>,
    interface: &'a str,
    fecho: Arc<Fecho>,
    titular: bool,
    contador: f64,
    latente: bool,
}

/// As latentes vão para o fim, entre si em ordem de contador.
fn saliencia(a: &Candidato, b: &Candidato) -> Ordering {
    a.latente
        .cmp(&b.latente)
        .then_with(|| if a.latente { b.contador.total_cmp(&a.contador) } else { Ordering::Equal })
        .then(a.fecho.nivel.cmp(&b.fecho.nivel))
        .then(b.fecho.folga.total_cmp(&a.fecho.folga))
        .then(b.titular.cmp(&a.titular))
        .then(b.contador.total_cmp(&a.contador))
        .then_with(|| a.unidade.hash.cmp(&b.unidade.hash))
        .then_with(|| a.interface.cmp(b.interface))
}

pub struct Resolucao<'a> {
    unidades: &'a BTreeMap<String, Arc<Unidade>>,
    cache: &'a mut Cache,
    placar: &'a Placar,
    /// Unidades que conseguem rodar: todo encaixe tem ocupante que também roda.
    rodam: HashSet<String>,
}

impl<'a> Resolucao<'a> {
    pub fn nova(
        unidades: &'a BTreeMap<String, Arc<Unidade>>,
        cache: &'a mut Cache,
        placar: &'a Placar,
    ) -> Resolucao<'a> {
        let mut r = Resolucao { unidades, cache, placar, rodam: HashSet::new() };
        // Ponto fixo a partir do vazio: ciclos de dependência nunca entram.
        loop {
            let mut novos = Vec::new();
            for u in unidades.values() {
                if !r.rodam.contains(&u.hash) && r.falta(u).is_none() {
                    novos.push(u.hash.clone());
                }
            }
            if novos.is_empty() {
                return r;
            }
            r.rodam.extend(novos);
        }
    }

    /// Candidatos de um encaixe entre as unidades que rodam, do mais saliente.
    fn candidatos(&mut self, pede: &Unidade, import: &str) -> Vec<Candidato<'a>> {
        let unidades = self.unidades;
        let posto: Posto = (Some(pede.hash.clone()), import.to_string());
        let mut v = Vec::new();
        for u in unidades.values() {
            if u.hash == pede.hash || !self.rodam.contains(&u.hash) {
                continue;
            }
            for (nome, export) in &u.exporta {
                let chave = (pede.hash.clone(), import.to_string(), u.hash.clone(), nome.clone());
                let fecho = self
                    .cache
                    .0
                    .entry(chave)
                    .or_insert_with(|| fechar(&pede.importa[import], export).map(Arc::new))
                    .clone();
                if let Some(f) = fecho {
                    v.push(self.candidato(&posto, u, nome, f));
                }
            }
        }
        v.sort_by(saliencia);
        v
    }

    fn candidato(&self, posto: &Posto, u: &'a Arc<Unidade>, interface: &'a str, fecho: Arc<Fecho>) -> Candidato<'a> {
        let titular = self.placar.titular(posto, &u.hash);
        let contador = self.placar.contador(posto, &u.hash);
        let latente = self.placar.latente(posto, &u.hash);
        Candidato { unidade: u, interface, fecho, titular, contador, latente }
    }

    /// Por que a unidade não roda. `None` = roda.
    fn falta(&mut self, u: &Unidade) -> Option<String> {
        if let Some(p) = &u.problema {
            return Some(p.clone());
        }
        let vazio = u.importa.keys().find(|i| self.candidatos(u, i).is_empty());
        vazio.map(|i| format!("encaixe {i} não ligado"))
    }

    /// Unidades que não rodam, com o motivo visível.
    pub fn motivos(&mut self) -> BTreeMap<String, String> {
        let unidades = self.unidades;
        let mut motivos = BTreeMap::new();
        for u in unidades.values() {
            if !self.rodam.contains(&u.hash) {
                let motivo = self.falta(u).unwrap_or_else(|| "dependência circular".into());
                motivos.insert(u.hash.clone(), motivo);
            }
        }
        motivos
    }

    /// Liga uma unidade que roda, sem repetir ninguém no caminho.
    fn ligar(&mut self, u: &Arc<Unidade>, ultimo_recurso: bool, caminho: &mut Vec<String>) -> Option<Arc<Ligacao>> {
        caminho.push(u.hash.clone());
        let mut elos = BTreeMap::new();
        let mut completo = true;
        for import in u.importa.keys() {
            let mut elo = None;
            for c in self.candidatos(u, import) {
                if caminho.contains(&c.unidade.hash) {
                    continue;
                }
                if let Some(alvo) = self.ligar(c.unidade, c.latente, caminho) {
                    elo = Some(Elo { alvo, interface: c.interface.to_string(), fecho: c.fecho });
                    break;
                }
            }
            match elo {
                Some(e) => {
                    elos.insert(import.clone(), e);
                }
                None => {
                    completo = false;
                    break;
                }
            }
        }
        caminho.pop();
        completo.then(|| Arc::new(Ligacao { unidade: u.clone(), elos, ultimo_recurso }))
    }

    /// Liga uma unidade escolhida de fora, se ela roda.
    pub fn isolada(&mut self, u: &Arc<Unidade>) -> Option<Arc<Ligacao>> {
        self.rodam.contains(&u.hash).then(|| self.ligar(u, false, &mut Vec::new()))?
    }

    /// Ocupante de um encaixe do próprio host: exige tipos idênticos.
    pub fn do_host(&mut self, posto: &Posto, forma: &Interface) -> Option<(Arc<Ligacao>, String)> {
        let unidades = self.unidades;
        let mut v = Vec::new();
        for u in unidades.values() {
            if !self.rodam.contains(&u.hash) {
                continue;
            }
            for (nome, export) in &u.exporta {
                if export.declarada == forma.declarada {
                    let fecho = Fecho { nivel: 0, folga: 1.0, plano: adaptador::identidade(forma) };
                    v.push(self.candidato(posto, u, nome, Arc::new(fecho)));
                }
            }
        }
        v.sort_by(saliencia);
        v.into_iter().find_map(|c| Some((self.ligar(c.unidade, c.latente, &mut Vec::new())?, c.interface.to_string())))
    }
}
