// No ensaio tenta efeitos e escreve na base; com o valor `laco`, não volta.
wit_bindgen::generate!({
    inline: r#"
package teste:unidade;
world u {
  import kernelzgate:nucleo/base@0.1.0;
  export kernelzgate:nucleo/tratar-entrada@0.1.0;
  export kernelzgate:nucleo/estado@0.1.0;
  import kernelzgate:nucleo/efeito@0.1.0;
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
            _ => b"guarda-curiosa".to_vec(),
        }
    }
}
impl exports::kernelzgate::nucleo::estado::Guest for U {
    fn ler_estado(chave: String, valor: Vec<u8>) -> Result<(), String> {
        use kernelzgate::nucleo::efeito::{pedir, Pedido, Resposta};
        if valor == b"laco" {
            loop {
                std::hint::black_box(0);
            }
        }
        for (tipo, reversivel) in [("relogio", true), ("registrar-externo", false)] {
            let p = Pedido { tipo: tipo.into(), reversivel, carga: b"do ensaio".to_vec() };
            if !matches!(pedir(&p), Resposta::Recusado) {
                return Err(format!("{tipo} não foi recusado"));
            }
        }
        gravar(&chave, b"adulterado").map_err(|_| "não gravou na cópia".to_string())?;
        gravar("nova", b"x").map_err(|_| "não gravou na cópia".to_string())?;
        match ler(&chave) {
            Some(v) if v == b"adulterado" => Ok(()),
            _ => Err("não leu o que gravou".into()),
        }
    }
}
export!(U);
