wit_bindgen::generate!({
    inline: r#"
package teste:c3renomeada;
interface conta {
  somar: func(x: tuple<u64, u64, u64, u64, u64, u64>) -> tuple<u16, u16, u16, u16>;
}
world u {
  export conta;
}
"#,
    path: "../../../wit",
    world: "teste:c3renomeada/u",
    generate_all,
});

use exports::teste::c3renomeada::conta::Guest;

impl Guest for U {
    fn somar(x: (u64, u64, u64, u64, u64, u64)) -> (u16, u16, u16, u16) {
        let m = |v: u64| v as u16 + 200;
        (m(x.0), m(x.1), m(x.2), m(x.3))
    }
}

struct U;
export!(U);
