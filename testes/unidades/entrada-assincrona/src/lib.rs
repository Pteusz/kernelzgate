// Tudo `async`: a entrada, o encaixe e o efeito. Carga:
// "dobra N" | "dois N M" | "espera MS" | "efeito <tipo> <s|n> <texto>".
wit_bindgen::generate!({
    inline: r#"
package teste:entradaassincrona;
interface dobro {
  dobrar: async func(x: u32) -> u32;
}
world u {
  import dobro;
  import kernelzgate:nucleo/efeito@0.1.0;
  import wasi:clocks/monotonic-clock@0.3.0;
  export kernelzgate:nucleo/tratar-entrada@0.1.0;
}
package kernelzgate:nucleo@0.1.0 {
  interface efeito {
    record pedido { tipo: string, reversivel: bool, carga: list<u8> }
    variant resposta { feito(list<u8>), recusado, nao-ligado }
    pedir: async func(p: pedido) -> resposta;
  }
  interface tratar-entrada {
    record entrada { emissor: string, tipo: string, carga: list<u8> }
    tratar: async func(e: entrada) -> list<u8>;
  }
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
    world: "teste:entradaassincrona/u",
    generate_all,
});

use exports::kernelzgate::nucleo::tratar_entrada::{Entrada, Guest};
use kernelzgate::nucleo::efeito::{pedir, Pedido, Resposta};
use teste::entradaassincrona::dobro::dobrar;
use wasi::clocks::monotonic_clock::wait_for;

struct U;
impl Guest for U {
    async fn tratar(e: Entrada) -> Vec<u8> {
        let texto = String::from_utf8_lossy(&e.carga).into_owned();
        let (comando, resto) = texto.split_once(' ').unwrap_or((texto.as_str(), ""));
        let numeros: Vec<u32> = resto.split(' ').filter_map(|n| n.parse().ok()).collect();
        match comando {
            "dobra" => dobrar(numeros[0]).await.to_string().into_bytes(),
            "dois" => {
                let (a, b) = futures::future::join(dobrar(numeros[0]), dobrar(numeros[1])).await;
                format!("{a} {b}").into_bytes()
            }
            "espera" => {
                wait_for(u64::from(numeros[0]) * 1_000_000).await;
                b"esperou".to_vec()
            }
            _ => {
                let mut p = resto.splitn(3, ' ');
                let tipo = p.next().unwrap_or_default().to_string();
                let reversivel = p.next() == Some("s");
                let carga = p.next().unwrap_or_default().as_bytes().to_vec();
                match pedir(Pedido { tipo, reversivel, carga }).await {
                    Resposta::Feito(v) => [b"feito:".to_vec(), v].concat(),
                    Resposta::Recusado => b"recusado".to_vec(),
                    Resposta::NaoLigado => b"nao-ligado".to_vec(),
                }
            }
        }
    }
}
export!(U);
