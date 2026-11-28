mod comum;
#[path = "comum/oraculo.rs"]
mod oraculo;

use std::path::Path;

use kernelzgate::base::{Base, HOST};
use kernelzgate::encaixe::fechar;
use kernelzgate::instancia::{Instancia, ARQUIVO_BASE};
use kernelzgate::motor::Motor;
use kernelzgate::nucleo::{Carimbo, Entrada, Saida};
use kernelzgate::replay::replay;
use kernelzgate::unidade::{self, Unidade};
use serde_json::json;

const ENCAIXE: &str = "teste:c3pede/calculo";
/// Unidade, o export que ela oferece e o que o consumidor recebe dela,
/// na ordem de saliência esperada.
const PROVEDORES: [(&str, &str, &str); 3] = [
    ("c3-igual", "teste:c3igual/calculo", "11 12 13 14"),
    ("c3-estranha", "teste:c3estranha/calculo", "101 102 103 104"),
    ("c3-renomeada", "teste:c3renomeada/conta", "201 202 203 204"),
];

fn carregar(motor: &Motor, nome: &str) -> Unidade {
    Unidade::carregar(motor, &std::fs::read(comum::wasm(nome)).unwrap()).unwrap()
}

fn hash(nome: &str) -> String {
    unidade::hash(&std::fs::read(comum::wasm(nome)).unwrap())
}

fn enviar(i: &mut Instancia) -> Saida {
    let e = Entrada { emissor: "t".into(), tipo: "t".into(), carga: vec![] };
    i.entrada(&e).unwrap().1
}

fn ok(texto: &str) -> Saida {
    Saida::Ok(texto.as_bytes().to_vec())
}

fn carimbos(pasta: &Path) -> Vec<Carimbo> {
    let base = Base::abrir(&pasta.join(ARQUIVO_BASE), "i").unwrap();
    base.eventos(u64::MAX)
        .unwrap()
        .iter()
        .filter(|e| e.dono == HOST && e.chave == "carimbo")
        .map(|e| serde_json::from_slice(&e.valor).unwrap())
        .collect()
}

/// O host, com componentes reais, chega ao mesmo nível e folga que o oráculo
/// calcula para os mesmos grafos.
#[test]
fn c3_com_componentes_reais_confere_com_o_oraculo() {
    let motor = Motor::novo().unwrap();
    let pede = carregar(&motor, "c3-pede");
    let encaixe = &pede.importa[ENCAIXE];
    let provedores: Vec<(Unidade, &str)> =
        PROVEDORES.iter().map(|(n, i, _)| (carregar(&motor, n), *i)).collect();

    let pares: Vec<_> = PROVEDORES
        .iter()
        .zip(&provedores)
        .map(|((n, ..), (u, i))| {
            json!({"nome": n, "a": oraculo::exportar(&encaixe.grafo), "b": oraculo::exportar(&u.exporta[*i].grafo)})
        })
        .collect();
    let t = comum::Temp::nova("c3-oraculo");
    let arquivo = t.0.join("grafos.json");
    std::fs::write(&arquivo, json!({ "pares": pares }).to_string()).unwrap();
    let resposta = oraculo::rodar(Some(&arquivo));

    let mut fechos = Vec::new();
    for (p, (u, i)) in resposta["pares"].as_array().unwrap().iter().zip(&provedores) {
        let nome = p["nome"].as_str().unwrap();
        oraculo::conferir(p, &oraculo::grafo(&p["a"]), &oraculo::grafo(&p["b"]));
        let f = fechar(encaixe, &u.exporta[*i]).unwrap_or_else(|| panic!("{nome} não fecha"));
        assert_eq!(u64::from(f.nivel), p["tau08"]["nivel"].as_u64().unwrap(), "{nome}: nível");
        assert!((f.folga - p["tau08"]["folga"].as_f64().unwrap()).abs() < 1e-9, "{nome}: folga");
        println!("c3- {nome}: nível {} folga {} (tau 1,0: {})", f.nivel, f.folga, p["tau10"]);
        fechos.push((f.nivel, f.folga));
    }
    assert_eq!(fechos[0], (0, 1.0));
    assert_eq!(fechos[1].0, 0);
    assert!(fechos[1].1 < 1.0);
    assert_eq!(fechos[2].0, 2);
}

/// Saliência: menor nível, depois maior folga. Os arquivos têm nomes sem sentido
/// de propósito: o host não pode depender deles.
#[test]
fn ocupa_o_mais_saliente_e_adapta_os_valores() {
    let t = comum::Temp::nova("saliencia");
    let pasta = comum::instancia(&t, "i", &["c3-pede"]);
    let motor = Motor::novo().unwrap();
    let mut i = Instancia::abrir(motor.clone(), &pasta).unwrap();

    match enviar(&mut i) {
        Saida::NaoLigado(m) => assert!(m.contains(&format!("encaixe {ENCAIXE} não ligado")), "{m}"),
        outra => panic!("{outra:?}"),
    }
    for (n, (unidade, ..)) in PROVEDORES.iter().enumerate() {
        std::fs::copy(comum::wasm(unidade), pasta.join(format!("unidades/z{}.wasm", 9 - n))).unwrap();
    }
    for (n, (unidade, _, saida)) in PROVEDORES.iter().enumerate() {
        assert_eq!(enviar(&mut i), ok(saida), "{unidade}");
        let c = carimbos(&pasta);
        let (interno, externo) = (&c[c.len() - 2], &c[c.len() - 1]);
        assert_eq!(interno.encaixe, ENCAIXE);
        assert_eq!(interno.consumidor, Some(hash("c3-pede")));
        assert_eq!(interno.ocupante, Some(hash(unidade)));
        assert_eq!(interno.resultado, "ok");
        assert!(interno.combustivel_usado > 0);
        assert!(interno.combustivel_usado < externo.combustivel_usado);
        std::fs::remove_file(pasta.join(format!("unidades/z{}.wasm", 9 - n))).unwrap();
    }
    assert!(matches!(enviar(&mut i), Saida::NaoLigado(_)));
    replay(motor, &pasta, u64::MAX).unwrap();
}

#[test]
fn quebra_do_ocupante_nao_e_culpa_de_quem_chamou() {
    let t = comum::Temp::nova("dependencia");
    let pasta = comum::instancia(&t, "i", &["c3-pede", "c3-quebra"]);
    let motor = Motor::novo().unwrap();
    let mut i = Instancia::abrir(motor.clone(), &pasta).unwrap();
    assert_eq!(enviar(&mut i), Saida::Quebra("dependencia".into()));
    let resultados: Vec<String> = carimbos(&pasta).into_iter().map(|c| c.resultado).collect();
    assert_eq!(resultados, ["quebra:trap", "quebra:dependencia"]);
    replay(motor, &pasta, u64::MAX).unwrap();
}

#[test]
fn host_nao_referencia_unidade_pelo_nome() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let nomes: Vec<String> = std::fs::read_dir(raiz.join("../testes/unidades"))
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.path().join("Cargo.toml").exists())
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    assert!(nomes.len() > 5);
    for arquivo in std::fs::read_dir(raiz.join("src")).unwrap() {
        let texto = std::fs::read_to_string(arquivo.unwrap().path()).unwrap();
        for n in &nomes {
            for forma in [format!("\"{n}"), format!("{n}.wasm"), format!("teste:{}", n.replace('-', ""))] {
                assert!(!texto.contains(&forma), "o host menciona {forma}");
            }
        }
    }
}
