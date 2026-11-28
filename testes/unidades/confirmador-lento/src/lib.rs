// Confirmador `async`: diz sim, "nao..." diz não.
wit_bindgen::generate!({
    inline: r#"
package teste:confirmadorlento;
world u {
  export kernelzgate:nucleo/confirmar@0.1.0;
}
package kernelzgate:nucleo@0.1.0 {
  interface efeito {
    record pedido { tipo: string, reversivel: bool, carga: list<u8> }
    variant resposta { feito(list<u8>), recusado, nao-ligado }
    pedir: async func(p: pedido) -> resposta;
  }
  interface confirmar {
    use efeito.{pedido};
    confirmar: async func(p: pedido) -> bool;
  }
}
"#,
    world: "teste:confirmadorlento/u",
    generate_all,
});

use exports::kernelzgate::nucleo::confirmar::{Guest, Pedido};

struct U;
impl Guest for U {
    async fn confirmar(p: Pedido) -> bool {
        !p.carga.starts_with(b"nao")
    }
}
export!(U);
