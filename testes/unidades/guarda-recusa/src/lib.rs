// Segunda versão que não sabe ler a chave `segredo`.
wit_bindgen::generate!({
    inline: r#"
package teste:unidade;
world u {
  import kernelzgate:nucleo/base@0.1.0;
  export kernelzgate:nucleo/tratar-entrada@0.1.0;
  export kernelzgate:nucleo/estado@0.1.0;
}
"#,
    path: "../../../wit",
    world: "teste:unidade/u",
    generate_all,
});

use exports::kernelzgate::nucleo::tratar_entrada::{Entrada, Guest};
use kernelzgate::nucleo::base::{gravar, ler, ErroBase};

struct U;
impl Guest for U {
    fn tratar(e: Entrada) -> Vec<u8> {
        let texto = String::from_utf8_lossy(&e.carga).into_owned();
        let mut p = texto.splitn(3, ' ');
        match (p.next(), p.next(), p.next()) {
            (Some("g"), Some(chave), Some(valor)) => match gravar(chave, valor.as_bytes()) {
                Ok(v) => format!("v{v}").into_bytes(),
                Err(ErroBase::ForaDoNamespace) => b"fora-do-namespace".to_vec(),
                Err(ErroBase::TamanhoExcedido) => b"tamanho-excedido".to_vec(),
            },
            (Some("l"), Some(chave), _) => ler(chave).unwrap_or_else(|| b"nada".to_vec()),
            _ => b"guarda-recusa".to_vec(),
        }
    }
}
impl exports::kernelzgate::nucleo::estado::Guest for U {
    fn ler_estado(chave: String, _valor: Vec<u8>) -> Result<(), String> {
        if chave == "segredo" {
            Err("formato antigo".into())
        } else {
            Ok(())
        }
    }
}
export!(U);
