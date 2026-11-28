wit_bindgen::generate!({
    inline: r#"
package teste:c3quebra;
interface calculo {
  calcular: func(p: tuple<u32, u32, u32, u32, u32, u32>) -> tuple<u32, u32, u32, u32>;
}
world u {
  export calculo;
}
"#,
    path: "../../../wit",
    world: "teste:c3quebra/u",
    generate_all,
});

use exports::teste::c3quebra::calculo::Guest;

impl Guest for U {
    fn calcular(_: (u32, u32, u32, u32, u32, u32)) -> (u32, u32, u32, u32) {
        panic!("quebra de proposito")
    }
}

struct U;
export!(U);
