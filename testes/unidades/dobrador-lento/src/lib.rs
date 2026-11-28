// `async func`: espera 1 ms de verdade (5 s se x = 999) e devolve o dobro mais um.
wit_bindgen::generate!({
    inline: r#"
package teste:dobradorlento;
interface dobro {
  dobrar: async func(x: u32) -> u32;
}
world u {
  import wasi:clocks/monotonic-clock@0.3.0;
  export dobro;
}
package wasi:clocks@0.3.0 {
  interface types {
    type duration = u64;
  }
  interface monotonic-clock {
    use types.{duration};
    wait-for: async func(how-long: duration);
  }
}
"#,
    world: "teste:dobradorlento/u",
    generate_all,
});

struct U;
impl exports::teste::dobradorlento::dobro::Guest for U {
    async fn dobrar(x: u32) -> u32 {
        let ms = if x == 999 { 5_000 } else { 1 };
        wasi::clocks::monotonic_clock::wait_for(ms * 1_000_000).await;
        x * 2 + 1
    }
}
export!(U);
