mod comum;

use std::path::Path;

use ed25519_dalek::{Signer, SigningKey};
use kernelzgate::base::{Base, Evento, HOST};
use kernelzgate::instancia::{Instancia, ARQUIVO_BASE};
use kernelzgate::linhagem::{Manifesto, Registro, ENSAIO};
use kernelzgate::membrana::ARQUIVO_EXTERNO;
use kernelzgate::motor::Motor;
use kernelzgate::nucleo::{Entrada, Saida};
use kernelzgate::replay::replay;
use kernelzgate::unidade;

fn abrir(pasta: &Path) -> Instancia {
    Instancia::abrir(Motor::novo().unwrap(), pasta).unwrap()
}

fn enviar(i: &mut Instancia, carga: &str) -> String {
    let e = Entrada { emissor: "a".into(), tipo: "t".into(), carga: carga.into() };
    match i.entrada(&e).unwrap().1 {
        Saida::Ok(b) => String::from_utf8(b).unwrap(),
        outra => panic!("{outra:?}"),
    }
}

fn hash(nome: &str) -> String {
    unidade::hash(&std::fs::read(comum::wasm(nome)).unwrap())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Instala o manifesto de `nome`, assinado com a chave de semente `semente`.
fn assinar(pasta: &Path, nome: &str, anterior: Option<&str>, semente: u8) {
    let chave = SigningKey::from_bytes(&[semente; 32]);
    let (hash, anterior) = (hash(nome), anterior.map(hash));
    let mensagem = Manifesto::mensagem("agente", &hash, anterior.as_deref());
    let m = Manifesto {
        linhagem: "agente".into(),
        hash,
        anterior,
        chave_publica: hex(&chave.verifying_key().to_bytes()),
        assinatura: hex(&chave.sign(mensagem.as_bytes()).to_bytes()),
    };
    let arquivo = pasta.join("unidades").join(format!("{nome}.linhagem.json"));
    std::fs::write(arquivo, serde_json::to_vec(&m).unwrap()).unwrap();
}

fn eventos(pasta: &Path) -> Vec<Evento> {
    Base::abrir(&pasta.join(ARQUIVO_BASE), "i").unwrap().eventos(u64::MAX).unwrap()
}

fn ensaios(pasta: &Path) -> Vec<Registro> {
    eventos(pasta)
        .iter()
        .filter(|e| e.dono == HOST && e.chave == ENSAIO)
        .map(|e| serde_json::from_slice(&e.valor).unwrap())
        .collect()
}

fn conferir_replay(pasta: &Path) {
    replay(Motor::novo().unwrap(), pasta, u64::MAX).unwrap();
}

/// v1 assinada que já gravou `a` e `segredo`.
fn com_v1(t: &comum::Temp) -> (std::path::PathBuf, Instancia) {
    let pasta = comum::instancia(t, "i", &["anotador"]);
    assinar(&pasta, "anotador", None, 1);
    let mut i = abrir(&pasta);
    assert_eq!(enviar(&mut i, "g a um"), "v1");
    assert_eq!(enviar(&mut i, "g segredo antigo"), "v1");
    (pasta, i)
}

/// Deixa só a v2 instalada, para ela atender.
fn ler_com_a_v2(pasta: &Path, i: &mut Instancia) -> String {
    comum::remover(pasta, "anotador");
    enviar(i, "l a")
}

#[test]
fn heranca_passa_o_namespace_e_a_v1_nao_grava_mais() {
    let t = comum::Temp::nova("herda");
    let (pasta, mut i) = com_v1(&t);
    let antes = eventos(&pasta).last().unwrap().seq;
    comum::instalar(&pasta, "guarda-nova");
    assinar(&pasta, "guarda-nova", Some("anotador"), 1);

    // A v1 continua titular do posto de entrada: lê, mas já não grava.
    assert_eq!(enviar(&mut i, "g a do-velho"), "fora-do-namespace");
    assert_eq!(enviar(&mut i, "l a"), "um");
    let e = ensaios(&pasta);
    assert_eq!((e.len(), e[0].herdou, &e[0].motivo), (1, true, &None));

    assert_eq!(ler_com_a_v2(&pasta, &mut i), "um");
    assert_eq!(enviar(&mut i, "g a dois"), "v2");
    assert_eq!(enviar(&mut i, "l a"), "dois");

    // De volta com a v1, depois de reabrir: a decisão está no log.
    comum::remover(&pasta, "guarda-nova");
    comum::instalar(&pasta, "anotador");
    let mut i = abrir(&pasta);
    assert_eq!(enviar(&mut i, "g a tres"), "fora-do-namespace");
    assert_eq!(enviar(&mut i, "l a"), "dois");
    assert_eq!(ensaios(&pasta).len(), 1);

    conferir_replay(&pasta);
    replay(Motor::novo().unwrap(), &pasta, antes).unwrap();
}

#[test]
fn outra_chave_ou_sem_manifesto_nao_herda() {
    for chave in [Some(2), None] {
        let t = comum::Temp::nova("nao-herda");
        let (pasta, mut i) = com_v1(&t);
        comum::instalar(&pasta, "guarda-nova");
        if let Some(chave) = chave {
            assinar(&pasta, "guarda-nova", Some("anotador"), chave);
        }
        assert_eq!(enviar(&mut i, "g a ainda-v1"), "v2", "a v1 segue dona");
        assert_eq!(ler_com_a_v2(&pasta, &mut i), "nada");
        assert_eq!(enviar(&mut i, "g a proprio"), "v1", "namespace próprio");
        assert!(ensaios(&pasta).is_empty());
        conferir_replay(&pasta);
    }
}

#[test]
fn assinatura_adulterada_nao_vale() {
    let t = comum::Temp::nova("adulterado");
    let (pasta, mut i) = com_v1(&t);
    comum::instalar(&pasta, "guarda-nova");
    // Manifesto assinado para outro conteúdo, com o hash trocado depois.
    assinar(&pasta, "guarda-recusa", Some("anotador"), 1);
    let de = pasta.join("unidades/guarda-recusa.linhagem.json");
    let texto = std::fs::read_to_string(&de).unwrap().replace(&hash("guarda-recusa"), &hash("guarda-nova"));
    std::fs::remove_file(de).unwrap();
    std::fs::write(pasta.join("unidades/guarda-nova.linhagem.json"), texto).unwrap();

    assert_eq!(ler_com_a_v2(&pasta, &mut i), "nada");
    assert_eq!(i.sem_linhagem["guarda-nova.linhagem.json"], "assinatura não confere");
    assert!(ensaios(&pasta).is_empty());
}

#[test]
fn recusa_no_ensaio_deixa_as_versoes_conviverem() {
    let t = comum::Temp::nova("recusa");
    let (pasta, mut i) = com_v1(&t);
    comum::instalar(&pasta, "guarda-recusa");
    assinar(&pasta, "guarda-recusa", Some("anotador"), 1);

    assert_eq!(enviar(&mut i, "g a ainda-v1"), "v2");
    let e = ensaios(&pasta);
    assert_eq!((e.len(), e[0].herdou), (1, false));
    assert_eq!(e[0].motivo.as_deref(), Some("chave segredo: formato antigo"));
    let membros = i.nucleo.linhagens().unwrap();
    assert_eq!(membros.dados(&hash("guarda-recusa")), hash("guarda-recusa"));

    assert_eq!(ler_com_a_v2(&pasta, &mut i), "nada");
    assert_eq!(enviar(&mut i, "g a meu"), "v1");
    conferir_replay(&pasta);
}

#[test]
fn o_ensaio_nao_faz_efeito_nem_grava_na_base() {
    let t = comum::Temp::nova("curiosa");
    let (pasta, mut i) = com_v1(&t);
    let antes = eventos(&pasta).len();
    comum::instalar(&pasta, "guarda-curiosa");
    assinar(&pasta, "guarda-curiosa", Some("anotador"), 1);

    assert_eq!(enviar(&mut i, "l a"), "um");
    // `Ok` só sai se os dois efeitos foram recusados e a cópia aceitou a escrita.
    assert_eq!(ensaios(&pasta)[0].motivo, None);
    assert!(!pasta.join(ARQUIVO_EXTERNO).exists());
    let novos = &eventos(&pasta)[antes..];
    assert!(novos.iter().all(|e| e.dono == HOST && e.chave != "efeito"), "{novos:?}");
    assert_eq!(ler_com_a_v2(&pasta, &mut i), "um");
    assert_eq!(enviar(&mut i, "l nova"), "nada");
    conferir_replay(&pasta);
}

#[test]
fn ensaio_que_nao_termina_falha() {
    let t = comum::Temp::nova("ensaio-laco");
    let (pasta, mut i) = com_v1(&t);
    assert_eq!(enviar(&mut i, "g a laco"), "v2");
    comum::instalar(&pasta, "guarda-curiosa");
    assinar(&pasta, "guarda-curiosa", Some("anotador"), 1);

    assert_eq!(enviar(&mut i, "l a"), "laco");
    let e = ensaios(&pasta);
    assert!(!e[0].herdou);
    let motivo = e[0].motivo.as_deref().unwrap();
    assert!(motivo.starts_with("chave a: quebra:"), "{motivo}");
    conferir_replay(&pasta);
}

#[test]
fn sem_estado_so_herda_se_nao_havia_chave() {
    let t = comum::Temp::nova("sem-estado");
    let (pasta, mut i) = com_v1(&t);
    comum::instalar(&pasta, "guarda-sem-estado");
    assinar(&pasta, "guarda-sem-estado", Some("anotador"), 1);
    assert_eq!(ler_com_a_v2(&pasta, &mut i), "nada");
    assert!(!ensaios(&pasta)[0].herdou);

    // v1 sem nada gravado: herda, e a v1 deixa de gravar.
    let pasta = comum::instancia(&t, "vazia", &["anotador"]);
    assinar(&pasta, "anotador", None, 1);
    let mut i = abrir(&pasta);
    assert_eq!(enviar(&mut i, "l a"), "nada");
    comum::instalar(&pasta, "guarda-sem-estado");
    assinar(&pasta, "guarda-sem-estado", Some("anotador"), 1);
    assert_eq!(enviar(&mut i, "g a x"), "fora-do-namespace");
    assert!(ensaios(&pasta)[0].herdou);
    conferir_replay(&pasta);
}

#[test]
fn quem_ja_foi_sucedida_nao_passa_dados_de_novo() {
    let t = comum::Temp::nova("sucedida");
    let (pasta, mut i) = com_v1(&t);
    comum::instalar(&pasta, "guarda-nova");
    assinar(&pasta, "guarda-nova", Some("anotador"), 1);
    assert_eq!(enviar(&mut i, "l a"), "um");
    comum::instalar(&pasta, "guarda-curiosa");
    assinar(&pasta, "guarda-curiosa", Some("anotador"), 1);
    assert_eq!(enviar(&mut i, "l a"), "um");
    let e = ensaios(&pasta);
    assert_eq!((e.len(), e[1].herdou), (2, false));
    assert_eq!(e[1].motivo.as_deref(), Some("a anterior já foi sucedida"));
    conferir_replay(&pasta);
}
