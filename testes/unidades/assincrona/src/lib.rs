// Compilada para wasm32-wasip3: export async e std sobre WASI 0.3.
wit_bindgen::generate!({
    inline: r#"
package teste:unidade;
world u {
  export dobrar: async func(x: u32) -> u32;
}
"#,
    world: "teste:unidade/u",
});

struct U;
impl Guest for U {
    async fn dobrar(x: u32) -> u32 {
        // std::env passa por wasi:cli/environment@0.3.0, que não libera nada.
        x * 2 + std::env::vars().count() as u32
    }
}
export!(U);
