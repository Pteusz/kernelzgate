wit_bindgen::generate!({
    inline: r#"
package teste:c3estranha;
interface calculo {
  calcular: func(p: tuple<u32, u32, u32, u32, u32, u32>) -> tuple<u32, u32, u32, u32, u32>;
}
world u {
  export calculo;
}
"#,
    path: "../../../wit",
    world: "teste:c3estranha/u",
    generate_all,
});

use exports::teste::c3estranha::calculo::Guest;

impl Guest for U {
    fn calcular(p: (u32, u32, u32, u32, u32, u32)) -> (u32, u32, u32, u32, u32) {
        (p.0 + 100, p.1 + 100, p.2 + 100, p.3 + 100, p.4 + 100)
    }
}

struct U;
export!(U);
