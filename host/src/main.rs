use std::path::PathBuf;

use anyhow::{bail, Result};
use kernelzgate::instancia::Instancia;
use kernelzgate::linhagem::Juizo;
use kernelzgate::motor::Motor;
use kernelzgate::replay;
use kernelzgate::servidor::Servidor;

const USO: &str = "uso: kernelzgate servir <instancia>... [--porta <n>]
     kernelzgate estado <instancia>
     kernelzgate replay <instancia> [--ate <seq>]";

const PORTA: u16 = 8620;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["servir", resto @ ..] => {
            let (pastas, porta) = match resto {
                [pastas @ .., "--porta", n] => (pastas, n.parse()?),
                pastas => (pastas, PORTA),
            };
            if pastas.is_empty() {
                bail!(USO);
            }
            let pastas: Vec<PathBuf> = pastas.iter().map(PathBuf::from).collect();
            let mut s = Servidor::novo(Motor::novo()?, &pastas, porta)?;
            println!("ouvindo em 127.0.0.1:{}", s.porta()?);
            s.atender()
        }
        ["estado", pasta] => estado(&PathBuf::from(pasta)),
        ["replay", pasta, resto @ ..] => {
            let ate = match resto {
                [] => u64::MAX,
                ["--ate", n] => n.parse()?,
                _ => bail!(USO),
            };
            let r = replay::replay(Motor::novo()?, &PathBuf::from(pasta), ate)?;
            println!(
                "idêntico: {} eventos, {} entradas, {} não reexecutadas (tempo)",
                r.eventos, r.entradas, r.nao_reexecutadas
            );
            Ok(())
        }
        _ => bail!(USO),
    }
}

fn curto(hash: &str) -> &str {
    &hash[..hash.len().min(8)]
}

/// Mostra o que está ligado, o que não roda e por quê.
fn estado(pasta: &std::path::Path) -> Result<()> {
    let mut i = Instancia::abrir(Motor::novo()?, pasta)?;
    println!("instância {}: {} unidades", i.nome, i.nucleo.unidades.len());
    for (arquivo, motivo) in &i.ignoradas {
        println!("ignorada {arquivo}: {motivo}");
    }
    for (hash, motivo) in i.nucleo.nao_rodam()? {
        println!("não roda {}: {motivo}", curto(&hash));
    }
    for (arquivo, motivo) in &i.sem_linhagem {
        println!("sem linhagem {arquivo}: {motivo}");
    }
    let manifestos: Vec<_> = i.nucleo.manifestos.values().cloned().collect();
    let linhagens = i.nucleo.linhagens()?;
    for (hash, m) in &linhagens.membros {
        let grava = if linhagens.grava(hash) { "grava" } else { "só lê (sucedida)" };
        println!("linhagem {}: {} {grava} em {}", m.linhagem, curto(hash), curto(linhagens.dados(hash)));
        if let Some(motivo) = &m.motivo {
            println!("  não herdou: {motivo}");
        }
    }
    for m in &manifestos {
        match linhagens.julgar(m) {
            Juizo::Membro => {}
            Juizo::Invalido(motivo) => println!("sem linhagem {}: {motivo}", curto(&m.hash)),
            Juizo::Pendente => println!("sem linhagem {}: a anterior não está registrada", curto(&m.hash)),
            _ => println!("linhagem {}: {} será decidida na próxima entrada", m.linhagem, curto(&m.hash)),
        }
    }
    let placar = i.nucleo.placar()?;
    for ((consumidor, encaixe), ocupacao) in &placar.postos {
        println!("encaixe {encaixe} de {}", consumidor.as_deref().map_or("host", curto));
        for hash in ocupacao.contadores.keys() {
            let posto = (consumidor.clone(), encaixe.clone());
            let contador = placar.contador(&posto, hash);
            let marca = match (placar.latente(&posto, hash), placar.titular(&posto, hash)) {
                (true, _) => " (latente)",
                (false, true) => " (titular)",
                _ => "",
            };
            println!("  {} contador {contador:.3}{marca}", curto(hash));
        }
    }
    Ok(())
}
