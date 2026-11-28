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

## Base e replay (E1)

- Eventos do host usam o dono `host`; os de uma unidade, o hash dela. O
  namespace é a coluna `dono`, não um prefixo na chave.
- Chave vazia ou com `/` → `fora-do-namespace`. Limites: chave 256 bytes,
  valor 1 MiB.
- Escritas de uma chamada que quebra permanecem (o log é só-insert).
- Cada unidade carregada é copiada para `<instancia>/objetos/<hash>.wasm`, para
  o replay continuar possível depois de atualizar `unidades/`.
- O conjunto de unidades é gravado (chave `unidades`) só quando muda.
- `origem` = `seq` do evento da entrada que causou o evento.
- Entradas com quebra por `tempo` dependem da máquina: o replay as copia e
  informa quantas não foram reexecutadas.
- Cada chamada usa uma instância nova da unidade; o estado vive na base.

## Primitivo (E2)

- Os índices de nós seguem a ordem dos ids, como o `sorted()` do oráculo; os
  desempates dependem disso.
- Hash de cor: SHA-256 truncado em 64 bits. Identidade: 256 bits.
- C3 vale pela versão C3a/C3b (`esperado4.json`). O C3 de `esperado.json`
  aparece como falso em `resultado_rodada6.json` porque foi substituído.
- O oráculo divide por zero ao comparar grafos sem arestas no nível 2 ou
  acima; o host devolve similaridade 1,0 quando não há nada a comparar.
- Custo incremental: vale o critério da rodada 6 (proporcional às identidades
  que mudaram). No grafo aleatório de 50 mil nós, até 8 recalculados por troca.
