wit_bindgen::generate!({
    inline: r#"
package teste:cadeia;
interface meio {
  fazer: func(texto: string) -> string;
}
world u {
  import meio;
  export kernelzgate:nucleo/tratar-entrada@0.1.0;
}
"#,
    path: "../../../wit",
    world: "teste:cadeia/u",
    generate_all,
});

use exports::kernelzgate::nucleo::tratar_entrada::{Entrada, Guest};

impl Guest for U {
    fn tratar(_: Entrada) -> Vec<u8> {
        teste::cadeia::meio::fazer("x");
        b"inicio".to_vec()
    }
}

struct U;
export!(U);
