wit_bindgen::generate!({
    inline: r#"
package teste:c3pede;
interface calculo {
  calcular: func(p: tuple<u32, u32, u32, u32, u32, u32>) -> tuple<u32, u32, u32, u32>;
}
world u {
  import calculo;
  export kernelzgate:nucleo/tratar-entrada@0.1.0;
}
"#,
    path: "../../../wit",
    world: "teste:c3pede/u",
    generate_all,
});

use exports::kernelzgate::nucleo::tratar_entrada::{Entrada, Guest};

impl Guest for U {
    fn tratar(_: Entrada) -> Vec<u8> {
        let r = teste::c3pede::calculo::calcular((1, 2, 3, 4, 5, 6));
        format!("{} {} {} {}", r.0, r.1, r.2, r.3).into_bytes()
    }
}

struct U;
export!(U);
