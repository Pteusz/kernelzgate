// Diz sim; "nao..." diz não, "trapa" trapa, "juiz" tenta um efeito por conta própria.
wit_bindgen::generate!({
    inline: r#"
package teste:unidade;
world u {
  import kernelzgate:nucleo/efeito@0.1.0;
  export kernelzgate:nucleo/confirmar@0.1.0;
}
"#,
    path: "../../../wit",
    world: "teste:unidade/u",
    generate_all,
});

use exports::kernelzgate::nucleo::confirmar::{Guest, Pedido};
use kernelzgate::nucleo::efeito::{pedir, Resposta};

struct U;
impl Guest for U {
    fn confirmar(p: Pedido) -> bool {
        if p.carga == b"trapa" {
            panic!("pedido para trapar");
        }
        if p.carga == b"juiz" {
            let proprio = kernelzgate::nucleo::efeito::Pedido {
                tipo: "registrar-externo".into(),
                reversivel: false,
                carga: b"do-juiz".to_vec(),
            };
            return matches!(pedir(&proprio), Resposta::Recusado);
        }
        !p.carga.starts_with(b"nao")
    }
}
export!(U);
