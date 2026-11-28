# Decisões

Onde a especificação não decide, vale o mais simples que passa nos testes.

## Substrato (E0)

- Unidades de teste são compiladas direto com `cargo build --target
  wasm32-wasip2` (ou `wasm32-wasip3`), que já produz componentes. Não usamos
  `cargo component`.
- Limites padrão por chamada: 50 milhões de combustível, 100 epochs de 10 ms,
  64 MiB de memória.
- WASI vazio: sem arquivos, ambiente, stdio ou rede. Relógios parados em zero e
  aleatoriedade determinística, para a unidade só observar o mundo pela
  membrana e o replay ser reproduzível.
