wit_bindgen::generate!({
    inline: r#"
package teste:cadeia;
interface meio {
  fazer: func(texto: string) -> string;
}
interface fim {
  contar: func(a: u32, b: u32) -> u32;
}
world u {
  import fim;
  export meio;
}
"#,
    path: "../../../wit",
    world: "teste:cadeia/u",
    generate_all,
});

use exports::teste::cadeia::meio::Guest;

impl Guest for U {
    fn fazer(_: String) -> String {
        teste::cadeia::fim::contar(2, 3);
        "meio".into()
    }
}

struct U;
export!(U);
