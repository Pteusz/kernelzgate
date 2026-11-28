use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use kernelzgate::primitivo::{Grafo, Mapa, No};
use serde_json::{json, Value};

fn raiz() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Roda o oráculo em Python. Com `grafos`, calcula os resultados para eles.
pub fn rodar(grafos: Option<&Path>) -> Value {
    let mut c = Command::new("python3");
    c.arg(raiz().join("host/tests/oraculo_exportar.py")).arg(raiz().join("oraculo"));
    if let Some(g) = grafos {
        c.arg(g);
    }
    let s = c.output().expect("python3 é necessário para comparar com o oráculo");
    assert!(s.status.success(), "{}", String::from_utf8_lossy(&s.stderr));
    serde_json::from_slice(&s.stdout).unwrap()
}

pub fn grafo(v: &Value) -> Grafo {
    let nos = v["nos"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(id, n)| {
            let no = No { tipo: n["tipo"].as_str().unwrap().into(), valor: n["valor"].as_str().map(Into::into) };
            (id.clone(), no)
        })
        .collect();
    let arestas = v["arestas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (texto(&a[0]), texto(&a[1]), texto(&a[2])))
        .collect();
    Grafo::novo(nos, arestas)
}

#[allow(dead_code)] // usado a partir do E3
pub fn exportar(g: &Grafo) -> Value {
    let nos: BTreeMap<&str, Value> = g
        .ids
        .iter()
        .zip(&g.nos)
        .map(|(id, n)| (id.as_str(), json!({"tipo": n.tipo, "valor": n.valor})))
        .collect();
    let arestas: Vec<Value> = g.arestas.iter().map(|(a, r, b)| json!([g.ids[*a], r, g.ids[*b]])).collect();
    json!({"nos": nos, "arestas": arestas})
}

fn texto(v: &Value) -> String {
    v.as_str().unwrap().to_string()
}

/// Mapeamento por ids, como o oráculo o descreve.
pub fn por_ids(a: &Grafo, b: &Grafo, m: &Mapa) -> BTreeMap<String, String> {
    m.iter().enumerate().filter_map(|(v, w)| w.map(|w| (a.ids[v].clone(), b.ids[w].clone()))).collect()
}

/// Compara um par nível a nível e na subida com tau 0,8 e 1,0.
pub fn conferir(p: &Value, a: &Grafo, b: &Grafo) {
    use kernelzgate::primitivo::{propor, similaridade, subir, NIVEIS};
    let nome = p["nome"].as_str().unwrap();
    for n in NIVEIS {
        let m = propor(a, b, n);
        let esperado: BTreeMap<String, String> = serde_json::from_value(p["niveis"][n as usize]["mapa"].clone()).unwrap();
        assert_eq!(por_ids(a, b, &m), esperado, "{nome}: mapeamento no nível {n}");
        if let Some(s) = p["niveis"][n as usize]["similaridade"].as_f64() {
            assert!((similaridade(a, b, &m, n) - s).abs() < 1e-12, "{nome}: similaridade no nível {n}");
        }
    }
    for (chave, tau) in [("tau08", 0.8), ("tau10", 1.0)] {
        let obtido = subir(a, b, tau).map(|c| (c.nivel as u64, c.folga));
        let esperado = p[chave].as_object().map(|o| (o["nivel"].as_u64().unwrap(), o["folga"].as_f64().unwrap()));
        assert_eq!(obtido.map(|o| o.0), esperado.map(|e| e.0), "{nome}: nível com tau {tau}");
        if let (Some(o), Some(e)) = (obtido, esperado) {
            assert!((o.1 - e.1).abs() < 1e-9, "{nome}: folga {} x {}", o.1, e.1);
        }
    }
}
