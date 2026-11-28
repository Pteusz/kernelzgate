wit_bindgen::generate!({
    inline: r#"
package teste:c3igual;
interface calculo {
  calcular: func(p: tuple<u32, u32, u32, u32, u32, u32>) -> tuple<u32, u32, u32, u32>;
}
world u {
  export calculo;
}
"#,
    path: "../../../wit",
    world: "teste:c3igual/u",
    generate_all,
});

use exports::teste::c3igual::calculo::Guest;

impl Guest for U {
    fn calcular(p: (u32, u32, u32, u32, u32, u32)) -> (u32, u32, u32, u32) {
        (p.0 + 10, p.1 + 10, p.2 + 10, p.3 + 10)
    }
}

struct U;
export!(U);
