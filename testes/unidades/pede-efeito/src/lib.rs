// Pede um efeito conforme a carga: "<tipo> <s|n reversível> <texto>".
wit_bindgen::generate!({
    inline: r#"
package teste:unidade;
world u {
  import kernelzgate:nucleo/efeito@0.1.0;
  export kernelzgate:nucleo/tratar-entrada@0.1.0;
}
"#,
    path: "../../../wit",
    world: "teste:unidade/u",
    generate_all,
});

use exports::kernelzgate::nucleo::tratar_entrada::{Entrada, Guest};
use kernelzgate::nucleo::efeito::{pedir, Pedido, Resposta};

struct U;
impl Guest for U {
    fn tratar(e: Entrada) -> Vec<u8> {
        let texto = String::from_utf8_lossy(&e.carga).into_owned();
        let mut p = texto.splitn(3, ' ');
        let tipo = p.next().unwrap_or_default().to_string();
        let reversivel = p.next() == Some("s");
        let carga = p.next().unwrap_or_default().as_bytes().to_vec();
        match pedir(&Pedido { tipo, reversivel, carga }) {
            Resposta::Feito(v) => [b"feito:".to_vec(), v].concat(),
            Resposta::Recusado => b"recusado".to_vec(),
            Resposta::NaoLigado => b"nao-ligado".to_vec(),
        }
    }
}
export!(U);
