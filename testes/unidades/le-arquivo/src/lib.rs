wit_bindgen::generate!({
    inline: r#"
package teste:unidade;
world u {
  export kernelzgate:nucleo/tratar-entrada@0.1.0;
}
"#,
    path: "../../../wit",
    world: "teste:unidade/u",
    generate_all,
});

use exports::kernelzgate::nucleo::tratar_entrada::{Entrada, Guest};
impl Guest for U {
    /// Devolve o que conseguiu enxergar do mundo de fora.
    fn tratar(e: Entrada) -> Vec<u8> {
        let caminho = String::from_utf8_lossy(&e.carga).into_owned();
        let arquivo = std::fs::read(&caminho).is_ok();
        let escrita = std::fs::write(&caminho, b"x").is_ok();
        let ambiente = std::env::vars().count();
        format!("leu={arquivo} escreveu={escrita} variaveis={ambiente}").into_bytes()
    }
}

struct U;
export!(U);
