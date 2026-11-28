#![allow(dead_code)]
pub mod host;

use std::path::PathBuf;

/// Caminho do .wasm de uma unidade de teste (gerado por scripts/construir-unidades.sh).
pub fn wasm(nome: &str) -> PathBuf {
    // As mesmas de scripts/construir-unidades.sh.
    const P3: [&str; 4] = ["assincrona", "dobrador-lento", "entrada-assincrona", "confirmador-lento"];
    wasm_alvo(nome, if P3.contains(&nome) { "wasm32-wasip3" } else { "wasm32-wasip2" })
}

fn wasm_alvo(nome: &str, alvo: &str) -> PathBuf {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../testes/unidades/target").join(alvo).join("release")
        .join(format!("{}.wasm", nome.replace('-', "_")));
    assert!(p.exists(), "rode scripts/construir-unidades.sh antes ({})", p.display());
    p
}

/// Pasta descartável, apagada quando o teste termina.
pub struct Temp(pub PathBuf);

impl Temp {
    pub fn nova(nome: &str) -> Temp {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!(
            "kg-{}-{}-{nome}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&p).unwrap();
        Temp(p)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Cria `<raiz>/<nome>/unidades/` com as unidades dadas e devolve a pasta.
pub fn instancia(raiz: &Temp, nome: &str, unidades: &[&str]) -> PathBuf {
    let p = raiz.0.join(nome);
    std::fs::create_dir_all(p.join("unidades")).unwrap();
    for u in unidades {
        instalar(&p, u);
    }
    p
}

pub fn instalar(pasta: &std::path::Path, unidade: &str) {
    std::fs::copy(wasm(unidade), pasta.join("unidades").join(format!("{unidade}.wasm"))).unwrap();
}

pub fn remover(pasta: &std::path::Path, unidade: &str) {
    std::fs::remove_file(pasta.join("unidades").join(format!("{unidade}.wasm"))).unwrap();
}
