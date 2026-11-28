// Rejeita saída com "ruim" e a interface de cálculo; vazia vale 0,5; "trapa" trapa.
wit_bindgen::generate!({
    inline: r#"
package teste:unidade;
world u {
  export kernelzgate:nucleo/verificar@0.1.0;
}
"#,
    path: "../../../wit",
    world: "teste:unidade/u",
    generate_all,
});

use exports::kernelzgate::nucleo::verificar::{Guest, Veredito};

fn tem(onde: &[u8], o_que: &[u8]) -> bool {
    onde.windows(o_que.len()).any(|j| j == o_que)
}

struct U;
impl Guest for U {
    fn verificar(encaixe: String, _entrada: Vec<u8>, saida: Vec<u8>) -> Veredito {
        if tem(&saida, b"trapa") {
            panic!("pedido para trapar");
        }
        if tem(&saida, b"ruim") || encaixe.contains("calculo") {
            return Veredito::Quebra("reprovada".into());
        }
        Veredito::Folga(if saida.is_empty() { 0.5 } else { 1.0 })
    }
}
export!(U);
