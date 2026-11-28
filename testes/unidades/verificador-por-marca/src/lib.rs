wit_bindgen::generate!({
    inline: r#"
package teste:cadeia;
world u {
  export kernelzgate:nucleo/verificar@0.1.0;
}
"#,
    path: "../../../wit",
    world: "teste:cadeia/u",
    generate_all,
});

use exports::kernelzgate::nucleo::verificar::{Guest, Veredito};

/// Folga 0,3 para a saída com "meio", 0,9 para as outras.
impl Guest for U {
    fn verificar(_: String, _: Vec<u8>, saida: Vec<u8>) -> Veredito {
        let meio = saida.windows(4).any(|j| j == b"meio");
        Veredito::Folga(if meio { 0.3 } else { 0.9 })
    }
}

struct U;
export!(U);
