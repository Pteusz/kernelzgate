mod comum;

use kernelzgate::motor::*;
use wasmtime::component::Val;

fn chamar(nome: &str, carga: &[u8], limites: Limites) -> Result<Vec<u8>, &'static str> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let motor = Motor::novo().unwrap();
    let componente = motor.compilar(&std::fs::read(comum::wasm(nome)).unwrap()).unwrap();
    rt.block_on(async {
        let mut store = nova_store(&motor, limites, ()).unwrap();
        let linker = novo_linker::<()>(&motor).unwrap();
        let inst = linker.instantiate_async(&mut store, &componente).await.map_err(|e| motivo(&e))?;
        let iface = inst
            .get_export_index(&mut store, None, "kernelzgate:nucleo/tratar-entrada@0.1.0")
            .unwrap();
        let f = inst.get_export_index(&mut store, Some(&iface), "tratar").unwrap();
        let f = inst.get_func(&mut store, f).unwrap();
        let entrada = Val::Record(vec![
            ("emissor".into(), Val::String("t".into())),
            ("tipo".into(), Val::String("t".into())),
            ("carga".into(), Val::List(carga.iter().map(|b| Val::U8(*b)).collect())),
        ]);
        let mut saida = [Val::Bool(false)];
        f.call_async(&mut store, &[entrada], &mut saida).await.map_err(|e| motivo(&e))?;
        let Val::List(l) = &saida[0] else { panic!("saída inesperada") };
        Ok(l.iter().map(|v| if let Val::U8(b) = v { *b } else { panic!() }).collect())
    })
}

#[test]
fn carrega_e_chama() {
    assert_eq!(chamar("eco", b"oi", Limites::default()).unwrap(), b"oi");
}

#[test]
fn laco_infinito_para_por_combustivel() {
    let l = Limites { combustivel: 1_000_000, epocas: 1_000_000, ..Default::default() };
    assert_eq!(chamar("laco-infinito", b"", l).unwrap_err(), "combustivel");
}

#[test]
fn laco_infinito_para_por_tempo() {
    let l = Limites { combustivel: u64::MAX, epocas: 5, ..Default::default() };
    assert_eq!(chamar("laco-infinito", b"", l).unwrap_err(), "tempo");
}

#[test]
fn unidade_nao_abre_arquivo_nem_ve_ambiente() {
    let t = comum::Temp::nova("arquivo");
    let alvo = t.0.join("segredo.txt");
    std::fs::write(&alvo, "segredo").unwrap();
    let saida = chamar("le-arquivo", alvo.to_str().unwrap().as_bytes(), Limites::default()).unwrap();
    assert_eq!(String::from_utf8(saida).unwrap(), "leu=false escreveu=false variaveis=0");
    assert_eq!(std::fs::read_to_string(&alvo).unwrap(), "segredo");
}

#[test]
fn trap_e_reconhecido() {
    assert_eq!(chamar("trapa", b"", Limites::default()).unwrap_err(), "trap");
}

#[test]
fn unidade_wasi_03_assincrona_roda() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let motor = Motor::novo().unwrap();
    let bytes = std::fs::read(comum::wasm_p3("assincrona")).unwrap();
    let componente = motor.compilar(&bytes).unwrap();
    let usa_03 = componente.component_type().imports(&motor.engine).any(|(n, _)| n.starts_with("wasi:") && n.contains("@0.3."));
    assert!(usa_03, "o componente deveria importar WASI 0.3");
    rt.block_on(async {
        let mut store = nova_store(&motor, Limites::default(), ()).unwrap();
        let linker = novo_linker::<()>(&motor).unwrap();
        let inst = linker.instantiate_async(&mut store, &componente).await.unwrap();
        let f = inst.get_func(&mut store, "dobrar").unwrap();
        let mut saida = [Val::Bool(false)];
        f.call_async(&mut store, &[Val::U32(21)], &mut saida).await.map_err(erro).unwrap();
        assert!(matches!(saida[0], Val::U32(42)), "{:?}", saida[0]);
    });
}
