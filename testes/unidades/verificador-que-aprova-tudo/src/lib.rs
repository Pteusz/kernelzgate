// Aprova qualquer coisa.
wit_bindgen::generate!({
    inline: r#"
package teste:unidade;
world u {
  export kernelzgate:nucleo/verificar@0.1.0;
}
"#,
    path: "../../../wit",
    world: "teste:unidade/u",
    generate_all,
});

use exports::kernelzgate::nucleo::verificar::{Guest, Veredito};

struct U;
impl Guest for U {
    fn verificar(_: String, _: Vec<u8>, _: Vec<u8>) -> Veredito {
        Veredito::Folga(1.0)
    }
}
export!(U);
