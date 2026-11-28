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

## E1 — Base e replay (concluída)

Log só-insert em SQLite, dono por chave, membrana `base` e replay.

Testes (`host/tests/e1_base.rs`), 4/4 passando:

- `UPDATE` e `DELETE` na tabela de eventos são recusados;
- a unidade B não lê nem grava na chave de A (chave com `/` é recusada);
- o replay reconstrói eventos idênticos, inclusive após trocar a unidade, e
  acusa divergência numa base adulterada;
- quebra e não-ligado são carimbados.

Nesta etapa o ocupante de `tratar-entrada` ainda é o primeiro por hash; a
resolução por saliência chega na E3.
