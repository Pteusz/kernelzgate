mod comum;

use std::path::Path;

use kernelzgate::base::{Base, HOST};
use kernelzgate::instancia::{Instancia, ARQUIVO_BASE};
use kernelzgate::juiz::VERIFICAR;
use kernelzgate::motor::Motor;
use kernelzgate::nucleo::{Carimbo, Entrada, Saida, TRATAR_ENTRADA};
use kernelzgate::replay::replay;
use kernelzgate::unidade::Unidade;

/// Metade do combustível padrão de uma chamada.
const METADE: u64 = 25_000_000;

fn abrir(pasta: &Path) -> Instancia {
    Instancia::abrir(Motor::novo().unwrap(), pasta).unwrap()
}

fn enviar(i: &mut Instancia, carga: &str) -> Saida {
    let e = Entrada { emissor: "a".into(), tipo: "t".into(), carga: carga.into() };
    i.entrada(&e).unwrap().1
}

fn hash(nome: &str) -> String {
    let bytes = std::fs::read(comum::wasm(nome)).unwrap();
    Unidade::carregar(&Motor::novo().unwrap(), &bytes).unwrap().hash.clone()
}

/// (contador, latente) de uma unidade num posto.
fn posto(i: &mut Instancia, consumidor: Option<&str>, encaixe: &str, unidade: &str) -> (f64, bool) {
    let placar = i.nucleo.placar().unwrap();
    let p = (consumidor.map(String::from), encaixe.to_string());
    (placar.contador(&p, unidade), placar.latente(&p, unidade))
}

fn carimbos(pasta: &Path, ocupante: &str) -> Vec<Carimbo> {
    let base = Base::abrir(&pasta.join(ARQUIVO_BASE), "i").unwrap();
    let eventos = base.eventos(u64::MAX).unwrap();
    eventos
        .iter()
        .filter(|e| e.dono == HOST && e.chave == "carimbo")
        .map(|e| serde_json::from_slice::<Carimbo>(&e.valor).unwrap())
        .filter(|c| c.ocupante.as_deref() == Some(ocupante))
        .collect()
}

fn conferir_replay(pasta: &Path) {
    replay(Motor::novo().unwrap(), pasta, u64::MAX).unwrap();
}

#[test]
fn trocar_o_verificador_devolve_a_latente() {
    let t = comum::Temp::nova("troca-verificador");
    let pasta = comum::instancia(&t, "i", &["eco", "verificador-rigido"]);
    let eco = hash("eco");
    let mut i = abrir(&pasta);
    for _ in 0..2 {
        assert!(matches!(enviar(&mut i, "ruim"), Saida::Quebra(_)));
    }
    assert!(posto(&mut i, None, TRATAR_ENTRADA, &eco).1);

    comum::remover(&pasta, "verificador-rigido");
    comum::instalar(&pasta, "verificador-que-aprova-tudo");
    i.recarregar().unwrap();
    assert_eq!(posto(&mut i, None, TRATAR_ENTRADA, &eco), (0.0, false));
    assert_eq!(enviar(&mut i, "ruim"), Saida::Ok(b"ruim".to_vec()));
    // Recomeçou em 0: um acerto vale 0,3.
    assert!((posto(&mut i, None, TRATAR_ENTRADA, &eco).0 - 0.3).abs() < 1e-12);
    // Sai tudo do log: o mesmo depois de reabrir.
    drop(i);
    let mut i = abrir(&pasta);
    assert!((posto(&mut i, None, TRATAR_ENTRADA, &eco).0 - 0.3).abs() < 1e-12);
    drop(i);
    conferir_replay(&pasta);
}

#[test]
fn unica_candidata_latente_e_tentada() {
    let t = comum::Temp::nova("ultimo-recurso");
    let pasta = comum::instancia(&t, "i", &["eco", "verificador-rigido"]);
    let eco = hash("eco");
    let mut i = abrir(&pasta);
    for _ in 0..2 {
        assert!(matches!(enviar(&mut i, "ruim"), Saida::Quebra(_)));
    }
    assert!(posto(&mut i, None, TRATAR_ENTRADA, &eco).1);
    assert_eq!(enviar(&mut i, "bom"), Saida::Ok(b"bom".to_vec()));
    let (c, latente) = posto(&mut i, None, TRATAR_ENTRADA, &eco);
    // Média móvel normal, sem recomeço: -0,51 + 0,3 * 1,51.
    assert!((c + 0.057).abs() < 1e-9 && !latente, "{c}");
    drop(i);
    conferir_replay(&pasta);
}

#[test]
fn juiz_unico_latente_continua_julgando() {
    let t = comum::Temp::nova("juiz-latente");
    let pasta = comum::instancia(&t, "i", &["eco", "verificador-rigido"]);
    let juiz = hash("verificador-rigido");
    let mut i = abrir(&pasta);
    for _ in 0..2 {
        assert!(matches!(enviar(&mut i, "trapa"), Saida::Ok(_)));
    }
    assert!(posto(&mut i, None, VERIFICAR, &juiz).1);
    assert_eq!(enviar(&mut i, "ruim"), Saida::Quebra("verificador: reprovada".into()));
    drop(i);
    conferir_replay(&pasta);
}

#[test]
fn unica_candidata_latente_de_um_encaixe_e_tentada() {
    let t = comum::Temp::nova("ultimo-recurso-encaixe");
    let pasta = comum::instancia(&t, "i", &["c3-pede", "c3-quebra"]);
    let (pede, quebra) = (hash("c3-pede"), hash("c3-quebra"));
    let mut i = abrir(&pasta);
    for _ in 0..3 {
        assert_eq!(enviar(&mut i, "x"), Saida::Quebra("dependencia".into()));
    }
    let passagens = carimbos(&pasta, &quebra);
    assert_eq!(passagens.len(), 3);
    assert!(passagens.iter().all(|c| c.consumidor.as_deref() == Some(pede.as_str())));
    assert!(passagens[2].combustivel_usado <= METADE);
    drop(i);
    conferir_replay(&pasta);
}

#[test]
fn ultimo_recurso_tem_metade_do_combustivel() {
    let t = comum::Temp::nova("meio-combustivel");
    let pasta = comum::instancia(&t, "i", &["laco-infinito"]);
    let laco = hash("laco-infinito");
    let mut i = abrir(&pasta);
    for _ in 0..3 {
        assert_eq!(enviar(&mut i, "x"), Saida::Quebra("combustivel".into()));
    }
    let usado: Vec<u64> = carimbos(&pasta, &laco).iter().map(|c| c.combustivel_usado).collect();
    assert!(usado[0] > METADE && usado[1] > METADE, "{usado:?}");
    assert!(usado[2] <= METADE && usado[2] > METADE / 2, "{usado:?}");
    drop(i);
    conferir_replay(&pasta);
}
