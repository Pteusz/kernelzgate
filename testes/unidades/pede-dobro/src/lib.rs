// Entrada síncrona com encaixe síncrono: devolve o dobro de 21.
wit_bindgen::generate!({
    inline: r#"
package teste:pededobro;
interface dobro {
  dobrar: func(x: u32) -> u32;
}
world u {
  import dobro;
  export kernelzgate:nucleo/tratar-entrada@0.1.0;
}
"#,
    path: "../../../wit",
    world: "teste:pededobro/u",
    generate_all,
});

use exports::kernelzgate::nucleo::tratar_entrada::{Entrada, Guest};

struct U;
impl Guest for U {
    fn tratar(_: Entrada) -> Vec<u8> {
        teste::pededobro::dobro::dobrar(21).to_string().into_bytes()
    }
}
export!(U);
