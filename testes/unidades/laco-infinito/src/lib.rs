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
    fn tratar(_: Entrada) -> Vec<u8> {
        let mut x = 0u64;
        loop {
            x = std::hint::black_box(x.wrapping_add(1));
        }
    }
}

struct U;
export!(U);
