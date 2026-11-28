wit_bindgen::generate!({
    inline: r#"
package teste:cadeia;
interface fim {
  contar: func(a: u32, b: u32) -> u32;
}
world u {
  export fim;
}
"#,
    path: "../../../wit",
    world: "teste:cadeia/u",
    generate_all,
});

use exports::teste::cadeia::fim::Guest;

impl Guest for U {
    fn contar(a: u32, b: u32) -> u32 {
        a + b
    }
}

struct U;
export!(U);
