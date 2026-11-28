// Dobra, de forma síncrona. 13 trapa.
wit_bindgen::generate!({
    inline: r#"
package teste:dobrador;
interface dobro {
  dobrar: func(x: u32) -> u32;
}
world u {
  export dobro;
}
"#,
    world: "teste:dobrador/u",
});

struct U;
impl exports::teste::dobrador::dobro::Guest for U {
    fn dobrar(x: u32) -> u32 {
        assert!(x != 13);
        x * 2
    }
}
export!(U);
