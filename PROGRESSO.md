# Progresso

## E0 — Esqueleto (concluída)

O host carrega um componente, chama uma função e aplica combustível, epoch e
limite de memória, com WASI vazio.

Testes (`host/tests/e0_esqueleto.rs`), 6/6 passando:

- carrega e chama (`eco`);
- laço infinito para por combustível e, separadamente, por tempo (`laco-infinito`);
- unidade não lê nem escreve arquivo e não vê variáveis de ambiente (`le-arquivo`);
- trap é reconhecido (`trapa`);
- componente compilado para `wasm32-wasip3` importa WASI 0.3, exporta função
  `async` e roda (`assincrona`).

Versões: Rust 1.100.1, Wasmtime 51.0.0, wit-bindgen 0.63.
