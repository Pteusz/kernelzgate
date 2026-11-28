//! Substrato: engine, limites por instância e WASI sem nada liberado.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Result};
use wasmtime::component::{Component, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder, Trap};
use wasmtime_wasi::{HostMonotonicClock, HostWallClock, WasiCtx, WasiCtxView, WasiView};

#[derive(Clone, Copy, Debug)]
pub struct Limites {
    pub combustivel: u64,
    /// Tempo máximo de uma chamada, em passos de 10 ms (epoch).
    pub epocas: u64,
    pub memoria: usize,
}

impl Default for Limites {
    fn default() -> Self {
        Limites { combustivel: 50_000_000, epocas: 100, memoria: 64 << 20 }
    }
}

pub const PASSO_EPOCA: Duration = Duration::from_millis(10);

#[derive(Clone)]
pub struct Motor {
    pub engine: Engine,
}

impl Motor {
    pub fn novo() -> Result<Motor> {
        let mut c = Config::new();
        c.consume_fuel(true);
        c.epoch_interruption(true);
        c.wasm_component_model_async(true);
        let engine = Engine::new(&c).map_err(erro)?;
        let fraco = engine.weak();
        std::thread::spawn(move || {
            while let Some(e) = fraco.upgrade() {
                e.increment_epoch();
                drop(e);
                std::thread::sleep(PASSO_EPOCA);
            }
        });
        Ok(Motor { engine })
    }

    pub fn compilar(&self, bytes: &[u8]) -> Result<Arc<Component>> {
        Component::new(&self.engine, bytes).map(Arc::new).map_err(erro)
    }
}

pub fn erro(e: wasmtime::Error) -> anyhow::Error {
    anyhow!("{e:#}")
}

// Relógio e aleatoriedade fixos: a unidade não observa o mundo por fora da
// membrana, e o replay continua determinístico.
struct Parado;
impl HostWallClock for Parado {
    fn resolution(&self) -> Duration {
        Duration::from_secs(1)
    }
    fn now(&self) -> Duration {
        Duration::ZERO
    }
}
impl HostMonotonicClock for Parado {
    fn resolution(&self) -> u64 {
        1
    }
    fn now(&self) -> u64 {
        0
    }
}

fn wasi_vazio() -> WasiCtx {
    let mut b = WasiCtx::builder();
    b.wall_clock(Parado)
        .monotonic_clock(Parado)
        .secure_random(wasmtime_wasi::random::Deterministic::new(vec![7; 32]))
        .insecure_random(wasmtime_wasi::random::Deterministic::new(vec![7; 32]))
        .insecure_random_seed(7)
        .allow_tcp(false)
        .allow_udp(false);
    b.build()
}

/// Estado de uma chamada. `T` é o contexto de quem chama (membrana).
pub struct Estado<T> {
    wasi: WasiCtx,
    tabela: ResourceTable,
    limites: StoreLimits,
    pub contexto: T,
}

impl<T: Send> WasiView for Estado<T> {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.wasi, table: &mut self.tabela }
    }
}

pub fn nova_store<T: Send + 'static>(motor: &Motor, limites: Limites, contexto: T) -> Result<Store<Estado<T>>> {
    let estado = Estado {
        wasi: wasi_vazio(),
        tabela: ResourceTable::new(),
        limites: StoreLimitsBuilder::new().memory_size(limites.memoria).trap_on_grow_failure(true).build(),
        contexto,
    };
    let mut store = Store::new(&motor.engine, estado);
    store.limiter(|e| &mut e.limites);
    store.set_fuel(limites.combustivel).map_err(erro)?;
    store.set_epoch_deadline(limites.epocas);
    Ok(store)
}

pub fn novo_linker<T: Send + 'static>(motor: &Motor) -> Result<Linker<Estado<T>>> {
    let mut l = Linker::new(&motor.engine);
    wasmtime_wasi::p2::add_to_linker_async(&mut l).map_err(erro)?;
    wasmtime_wasi::p3::add_to_linker(&mut l).map_err(erro)?;
    Ok(l)
}

/// Nome da quebra de substrato.
pub fn motivo(e: &wasmtime::Error) -> &'static str {
    match e.downcast_ref::<Trap>() {
        Some(Trap::OutOfFuel) => "combustivel",
        Some(Trap::Interrupt) => "tempo",
        _ => "trap",
    }
}
