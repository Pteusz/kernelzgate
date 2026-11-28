# Correções do V1 (E8 a E12)

Este arquivo é o contrato desta rodada. Ele complementa `ESPECIFICACAO-KERNELZGATE.md`
e vale acima dela onde as duas divergirem. As regras de trabalho da seção 0 da
especificação continuam valendo.

Ao fim de cada etapa, atualize três arquivos:
- **`ESPECIFICACAO-KERNELZGATE.md`:** a seção afetada, para que a especificação descreva o sistema que existe.
- **`DECISOES.md`:** toda escolha que este arquivo não fixou.
- **`PROGRESSO.md`.**

Origem destas correções: uma auditoria do commit `e97ceaf` contra o modelo. As
etapas E0–E7 estão corretas no que prometem. As correções tratam onde a
especificação simplificou demais, ou onde o código seguiu a especificação e
ela estava errada.

## E8 — Atribuição pela folga, e não para todos

**Problema:** `recorrencia.rs` desconta −1 de todo posto e unidade que respondeu
a uma entrada que não voltou. Isso pune peças inocentes e, com o tempo,
degrada arranjos que funcionam.

**Regra nova:** para cada entrada que não voltou, num nível em queda:

1. Junte os carimbos `ok` daquela entrada (todos com a mesma `origem`).
2. Se as folgas **diferem**, desconte −1 só da passagem de **menor folga**.
   Em empate exato na menor, desconte de todas as empatadas.
3. Se **todas as folgas são iguais** (por exemplo, todas 1,0 porque não há
   verificador), não desconte de ninguém. Grave um carimbo
   `desconhecido:atribuicao` com a origem. Atribuição sem informação é
   desconhecida, não falsa.

**Falha se:**
- num arranjo de 3 unidades em cadeia, com o verificador dando folga 0,9 / 0,3 /
  0,9, uma queda de recorrência desconta de mais de uma unidade, ou de outra
  unidade que não a de folga 0,3;
- sem verificador, alguma unidade perde contador por causa de recorrência;
- o carimbo `desconhecido:atribuicao` não aparece.

## E9 — A unidade latente volta quando o contexto muda

**Problema:** uma unidade latente fica fora daquele posto para sempre. Mas ela
falhou naquele contexto, e se o contexto muda, o julgamento antigo deixa de
valer.

**Regra nova:** uma unidade latente num posto volta a ser candidata nele em dois
casos:

1. **O contexto do posto mudou.** O ocupante do encaixe `verificar` que julga
   aquele posto mudou de hash. Nesse caso, o contador dela naquele posto
   recomeça em 0. Uma versão nova do consumidor já é um posto novo e não
   precisa de regra.
2. **Último recurso.** Se, sem as latentes, o encaixe ficaria **não ligado**, as
   latentes daquele posto são tentadas em ordem de contador, uma passagem
   por vez, com **metade do combustível padrão**. Se a passagem dá `ok`, o
   contador sobe pela média móvel normal, e ela só volta a titular se sair
   da faixa latente.

Nenhum estado novo é gravado: os dois casos saem dos carimbos e do conjunto de
unidades que já estão no log.

**Falha se:**
- trocar o verificador de um posto não devolve a latente à lista de candidatas;
- um posto cuja única candidata é latente responde `nao-ligado` em vez de
  tentá-la;
- a tentativa de último recurso usa mais que metade do combustível padrão.

## E10 — Encaixe assíncrono

**Problema:** a entrada é síncrona, então nenhum encaixe pode esperar I/O. Sem
isso não há como entrar com unidades de agente (chamadas a LLM e APIs).

**Regra nova:**
- A chamada a `tratar-entrada` e a qualquer encaixe pode ser `async func`
  (component model async, Wasmtime ≥ 46).
- Um encaixe síncrono e um assíncrono com a mesma forma correspondem no nível
  0. Ser async é propriedade da chamada, não da forma. O host adapta nos dois
  sentidos.
- O combustível e o epoch continuam valendo durante a espera. Esperar I/O
  não consome combustível, mas conta para o tempo (epoch).
- Os efeitos assíncronos (`efeito.pedir` async) passam pela mesma membrana, e a
  resposta é gravada na base como antes, para o replay.

**Falha se:**
- uma unidade com `async func` em encaixe não roda;
- uma unidade síncrona não consegue ocupar um encaixe declarado async, ou o
  contrário;
- o replay de uma entrada que passou por um efeito async não reproduz o
  resultado;
- uma espera que passa do limite de tempo não quebra por `tempo`.

## E11 — Linhagem declarada e continuidade por ensaio isolado

**Problema:** o dono da base é o hash da unidade, então uma versão nova perde
tudo o que a anterior gravou. Para agentes isso é fatal, porque o agente é o
contexto que persiste.

**Regra nova:** a herança exige duas condições ao mesmo tempo.

### Linhagem (identidade e responsabilidade)
- Ao lado do `.wasm` vai um manifesto `<nome>.linhagem.json`:
  `{ "linhagem": "<id>", "hash": "<sha256 do wasm>", "anterior": "<hash|null>",
  "chave_publica": "<ed25519>", "assinatura": "<sobre linhagem|hash|anterior>" }`.
- A primeira versão funda a linhagem com a sua chave. Toda versão seguinte
  precisa ser assinada **pela mesma chave** e apontar para um `anterior` que
  já existe na instância.
- Manifesto inválido ou ausente: a unidade roda normalmente, mas sem linhagem.
  Ela não herda nada.

### Continuidade estrutural (garantia), por ensaio isolado
- Interface mínima e **opcional**, separada das interfaces de oferta:
  ```wit
  interface estado {
    /// Recebe um valor gravado pela versão anterior. Devolve ok se esta
    /// versão sabe ler e operar sobre ele, ou o motivo se não sabe.
    ler-estado: func(chave: string, valor: list<u8>) -> result<_, string>;
  }
  ```
- O layout interno da base **não** entra em nenhuma interface de oferta.
- **Ensaio:** com a linhagem válida, o host tira um retrato (a versão mais
  recente de cada chave da versão anterior) e chama `ler-estado` para cada
  chave. Isso acontece numa instância isolada da v2: sem efeitos (todo
  `efeito.pedir` é recusado), sem gravar na base real, com orçamento próprio de
  combustível e tempo.
- **Passa** se todas as chaves devolvem `ok` dentro do orçamento. **Falha** na
  primeira recusa, trap ou estouro.
- O ensaio e o resultado são gravados no log (`ensaio`), com o motivo da falha.

### Resultado
| Linhagem | Ensaio | O que acontece |
|---|---|---|
| válida | passa | a v2 herda a base: o namespace passa a ser da **linhagem**, e a v2 lê e grava as chaves da v1 |
| válida | falha | as versões convivem: a v1 continua dona dos dados dela, a v2 começa com o próprio namespace, e o motivo fica visível |
| inválida ou ausente | — | não herda; pode ocupar encaixes como qualquer unidade |
| válida, sem `estado` | — | só herda se a versão anterior não tinha nenhuma chave gravada |

- Depois que a herança acontece, o dono das chaves é a linhagem. Hashes de
  versões antigas da mesma linhagem não gravam mais.
- A unidade de migração (para o caso "falha") fica fora desta etapa. Basta não
  haver nada que a impeça de ocupar um encaixe depois.
- O contador (placar) **não** é herdado. A versão nova é outra peça e começa do
  zero em cada posto. Ela herda os dados, não o histórico de desempenho.

**Falha se:**
- uma v2 assinada com outra chave herda a base;
- uma v2 sem manifesto herda a base, mesmo com `estado` e ensaio limpo;
- uma v2 assinada cuja `ler-estado` recusa uma chave herda a base;
- o ensaio consegue executar um efeito ou gravar na base real;
- depois da herança, a v1 (hash antigo) ainda consegue gravar;
- o replay de uma entrada anterior à herança não reproduz o resultado.

## E12 — Deploy em máquina limpa, retorno e reinício

**Problema:** o teste de falha da E7 ("deploy em VPS limpa") não foi executado,
porque os 20 s medidos foram na máquina que compila. Também não há retorno à
versão anterior nem volta depois de um reboot.

**Regra nova:**
- **Máquina limpa:** rodar o deploy do `dist/` em contêineres que nunca
  compilaram nada: `ubuntu:24.04`, `ubuntu:22.04` e `debian:12`. Se a glibc
  impedir rodar no 22.04 ou no Debian, gerar o binário estático (musl) ou
  documentar a versão mínima. Se não houver Docker ou permissão para isso na
  vps2, pare e diga o que falta. Não marque a etapa como feita.
- **Retorno:** o deploy mantém a versão anterior em `versoes/` e só aposenta
  essa versão depois de a nova responder num healthcheck (`GET /saude` → 200,
  com a lista de instâncias abertas). Se o healthcheck falhar em 30 s, a
  versão anterior volta sozinha.
- **Reinício:** `scripts/deploy.sh` instala, como opção, um serviço systemd de
  usuário (`systemctl --user`) que sobe o host no boot. Isso deve funcionar sem
  sudo, só com `loginctl enable-linger` documentado.

**Falha se:**
- em algum dos três contêineres, a instalação, do zero até o `GET /saude` = 200,
  passa de 5 min de máquina;
- um binário novo com defeito proposital (sai na inicialização) deixa o host
  fora do ar em vez de voltar à versão anterior;
- com o serviço instalado, o host não volta depois de `systemctl --user restart`.

## Ordem

E8 → E9 → E10 → E11 → E12. A E11 depende da E10 (o ensaio usa o mesmo caminho de
chamada). Ao fim de cada etapa: testes passando, os três arquivos atualizados,
commit e push. No fim, informe a lista de testes nova e o que ficou
**não verificado**.
