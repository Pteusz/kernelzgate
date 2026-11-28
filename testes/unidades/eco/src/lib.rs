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
    fn tratar(e: Entrada) -> Vec<u8> {
        e.carga
    }
}

struct U;
export!(U);
