use std::path::PathBuf;

use anyhow::{bail, Result};
use kernelzgate::motor::Motor;
use kernelzgate::replay;

const USO: &str = "uso: kernelzgate replay <instancia> [--ate <seq>]";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["replay", pasta, resto @ ..] => {
            let ate = match resto {
                [] => u64::MAX,
                ["--ate", n] => n.parse()?,
                _ => bail!(USO),
            };
            let r = replay::replay(Motor::novo()?, &PathBuf::from(pasta), ate)?;
            println!(
                "idêntico: {} eventos, {} entradas, {} não reexecutadas (tempo)",
                r.eventos, r.entradas, r.nao_reexecutadas
            );
            Ok(())
        }
        _ => bail!(USO),
    }
}
