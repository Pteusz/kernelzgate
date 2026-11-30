# Kernelzgate — especificação do núcleo mínimo (V1)

Esta especificação é o contrato da construção. Ela descreve **o que** o núcleo
precisa fazer e **como saber que falhou**. Onde ela não decide, decida pelo mais
simples que passe nos testes da etapa e registre a decisão em `DECISOES.md`.
As correções das etapas E8 a E12 estão em `CORRECOES-V1.md`.

## 0. Contexto e regras de trabalho

O kernelzgate é um sucessor do WordPress, com unidades (plugins) que se combinam
sem código de cola e servem tanto para sistemas quanto para agentes. Este
repositório começa **do zero**. Existe um projeto anterior (`/opt/modular-agentes`)
que serve só como referência do que não repetir. Não copie código dele.

Regras herdadas das falhas do projeto anterior:

1. **Um artefato só.** O binário de release que passa nos testes é o mesmo que
   roda em produção. Nada compila no servidor na hora de subir.
2. **Testes nunca tocam dados reais.** Cada execução de teste usa uma base
   descartável, criada e apagada pelo próprio teste.
3. **Sem cerimônia por etapa.** Uma etapa termina quando os testes dela passam
   e há um resumo curto em `PROGRESSO.md`. Sem tag por pacote nem sessão
   separada para implantar.
4. **O host nunca referencia uma unidade pelo nome.** Nada de nome de unidade,
   lista fixa ou configuração que ligue uma unidade a outra. A ligação é sempre
   feita pela resolução de encaixe (seção 4).
5. **Nenhum código de domínio** (imóvel, campanha, lead, post) no host. Domínio
   só existe dentro de unidades, e o V1 não tem unidades de domínio.
6. **Dado sem consumidor não é gravado.** Todo campo gravado na base precisa
   ter um leitor no código ou num teste.

Oráculo: os arquivos Python em `oraculo/` (`harness.py`, `rodada2.py`,
`rodada3.py`, `rodada6.py`, `combo.py` e os `esperado*.json`) são o protótipo
do primitivo. A implementação em Rust precisa reproduzir os resultados deles
(seção 3). O Python não roda em produção.

## 1. Substrato

- Host em **Rust**, binário único.
- **Wasmtime ≥ 46**, com component model e **WASI 0.3** (async nativo).
- Unidade = **componente WebAssembly** (`.wasm`) com interface **WIT**.
- Configuração do engine: `consume_fuel(true)`, `epoch_interruption(true)`,
  limite de memória por instância, WASI **sem nada liberado por padrão**
  (sem arquivos, ambiente nem stdio).

## 2. As quatro peças

| Peça | Definição | Onde mora |
|---|---|---|
| Unidade | componente .wasm, identificado pelo hash SHA-256 do arquivo | pasta `unidades/` da instância |
| Encaixe | uma interface que a unidade importa ("preciso de algo que receba A e devolva B") | o mundo WIT da unidade |
| Base | log só-insert, com um dono por chave | host |
| Laço | entrada de fora → resolução → chamada → carimbo | host |

Tudo o mais é unidade: usuários, permissões, painel, confirmador, verificador,
diagnóstico. O host não sabe o que é uma pessoa.

### 2.1 Interfaces que o host oferece (`package kernelzgate:nucleo`)

```wit
package kernelzgate:nucleo@0.1.0;

interface base {
  /// Grava uma nova versão da chave. Só funciona em chaves do namespace
  /// da própria unidade (o host prefixa com o hash dela). Nunca sobrescreve.
  gravar: func(chave: string, valor: list<u8>) -> result<u64, erro-base>;
  /// Lê a versão mais recente. Lê chaves de outra unidade só se ela as
  /// exportar como leitura (fora do V1: no V1, só lê as próprias).
  ler: func(chave: string) -> option<list<u8>>;
  enum erro-base { fora-do-namespace, tamanho-excedido }
}

interface efeito {
  /// Pede um efeito fora do host. O host classifica pelo tipo:
  /// reversível passa direto; irreversível vai ao encaixe "confirmador".
  record pedido { tipo: string, reversivel: bool, carga: list<u8> }
  variant resposta { feito(list<u8>), recusado, nao-ligado }
  pedir: func(p: pedido) -> resposta;
}
```

**Funções `async`.** `tratar`, `verificar`, `confirmar`, `efeito.pedir` e a
função de qualquer encaixe podem ser declaradas `async func` no WIT da própria
unidade. `async` é propriedade da chamada, não da forma: não entra no grafo, e
uma função de um jeito ocupa um encaixe declarado do outro no mesmo nível de
correspondência. O host atende cada import como quem pede o declarou e chama o
ocupante como ele se declarou. Enquanto uma unidade espera, não gasta
combustível, mas o tempo conta para o limite dela. Efeitos `async` passam pela
mesma membrana e a resposta é gravada igual.

Os efeitos do V1 são só dois, para teste: `relogio` (reversível, devolve a hora)
e `registrar-externo` (irreversível, só escreve num arquivo de teste). Toda
resposta de efeito é gravada na base (é o não determinismo da borda, que o
replay precisa).

### 2.2 Base

- Tabela de eventos só-insert: `(seq, lamport, instancia, dono, chave, versao, valor, origem)`.
- `dono` = hash da unidade que gravou, ou, numa linhagem (seção 2.3), o hash da
  versão que criou os dados. Gravar fora do namespace é recusado
  **por construção** (a unidade não tem como pedir o namespace de outra).
- O derivado nunca é gravado. Visões e estado atual são reconstruídos.
- **Replay:** `kernelzgate replay <instancia> --ate <seq>` reexecuta a partir
  das entradas e respostas gravadas e confere que o resultado é idêntico.
- Armazenamento: SQLite por instância é suficiente no V1.

### 2.3 Linhagem e herança de dados

Uma versão nova (outro hash) só herda a base da anterior com **linhagem**
assinada **e** ensaio aprovado.

Manifesto opcional `<nome>.linhagem.json`, ao lado de `<nome>.wasm`:

```json
{ "linhagem": "<id>", "hash": "<sha256 do wasm>", "anterior": "<hash|null>",
  "chave_publica": "<ed25519, hex>", "assinatura": "<hex>" }
```

A assinatura é sobre o texto `linhagem|hash|anterior` (`null` sem anterior). A
primeira versão funda a linhagem com a sua chave; toda seguinte é assinada pela
mesma chave e aponta para um `anterior` que já é membro na instância. Manifesto
inválido ou ausente: a unidade roda sem linhagem e não herda nada.

Interface opcional, separada das de oferta (não ocupa encaixe):

```wit
interface estado {
  ler-estado: func(chave: string, valor: list<u8>) -> result<_, string>;
}
```

**Ensaio.** O host tira o retrato (versão mais recente de cada chave da
anterior) e chama `ler-estado` para cada chave numa instância isolada da versão
nova, sobre uma cópia descartável: efeitos recusados, nada vai para a base real,
combustível e tempo próprios. Passa se todas devolvem `ok`. O resultado é
gravado no log (`ensaio`), com o motivo da falha.

| Linhagem | Ensaio | O que acontece |
|---|---|---|
| válida | passa | a nova herda: os dados passam a ser da linhagem, e ela lê e grava as chaves |
| válida | falha | convivem: a anterior continua dona; a nova começa vazia |
| inválida ou ausente | — | não herda; ocupa encaixes como qualquer unidade |
| válida, sem `estado` | — | só herda se a anterior não tinha chave gravada |

Depois da herança, as versões antigas leem mas não gravam (`fora-do-namespace`).
O contador não é herdado. A unidade de migração fica fora desta versão.

## 3. Primitivo (correspondência estrutural em níveis)

Portar para Rust o candidato **"dois modos + Merkle"** do oráculo (`rodada6.py`).

Representação: o host converte os tipos WIT de uma interface num **grafo
rotulado dirigido**. Os nós são tipos, campos, parâmetros e casos de variant,
e as arestas são relações (`campo`, `parametro`, `retorno`, `caso`, `elemento`).

Níveis de abstração (iguais para todos):

| Nível | Rótulo do nó | Rótulo da aresta |
|---|---|---|
| 0 | tipo + nome | relação |
| 1 | tipo | relação |
| 2 | — | relação |
| 3 | — | — |

Operações:

- `identidade(grafo) -> hash`: cor inicial por **Merkle topológico** (iterativo,
  sem recursão), depois **individualização-refinamento** até a partição ficar
  discreta. Grafos isomorfos têm o mesmo hash, e não isomorfos têm hashes
  diferentes (inclusive grafos regulares).
- `propor(a, b, nivel) -> mapeamento`: cores Merkle + WL por profundidade
  (3 rodadas); o que não casar é completado pelo WL simples.
- Similaridade (calculada pelo host, igual para qualquer candidato):
  níveis 0 e 1: `(arestas preservadas + rótulos iguais) / (máx. arestas + máx. nós)`;
  níveis 2 e 3: `arestas preservadas / máx. arestas`.
- **Recálculo incremental com parada antecipada:** ao mudar um nó, recalcular
  o Merkle subindo pelos dependentes e **parar onde o hash não mudar**.

**Teste de aceite do primitivo:** o resultado em Rust é idêntico ao do oráculo
em todos os casos de `esperado.json` a `esperado6.json` (C1, C1b, C2, C3a, C3b,
C4, C5, C6, C7, C8, C9, cadeia de 100 mil nós). Custos: 5.000 nós em menos de
500 ms, e a cadeia de 100 mil em menos de 2 s.

## 4. Resolução de encaixe (regra de ocupação)

Na instalação, e sempre que uma unidade entra ou sai:

1. Para cada encaixe (import) de cada unidade, os candidatos são as
   exportações das outras unidades da instância.
2. Ordenar os candidatos por **saliência**: menor nível de correspondência que
   fecha e, dentro do mesmo nível, maior folga, depois a titular (último
   ocupante), depois maior contador. As latentes naquele posto vão para o fim,
   entre si em ordem de contador (seção 5.1).
3. O mais saliente **é tentado**. Fecha se a similaridade é ≥ 0,8 **e** todo
   campo exigido pelo encaixe tem origem no mapeamento.
4. Se fecha no nível 0 com tipos idênticos, liga direto. Se fecha acima do
   nível 0, o host **gera um adaptador** a partir do mapeamento (renomear,
   reordenar, descartar o excedente).
5. Se nenhum candidato fecha, o encaixe fica **não ligado**. Isso não é erro:
   a unidade que depende dele não roda, e o motivo fica visível.
6. Um encaixe tem **um ocupante** por vez.

## 5. Laço

Entrada de fora no V1: **HTTP** (uma rota genérica `POST /entrada/<instancia>`).

1. A entrada é gravada na base (borda).
2. O laço resolve o encaixe de entrada (`kernelzgate:nucleo/tratar-entrada`,
   uma interface que alguma unidade exporta) e chama o ocupante com um limite
   de combustível.
3. Toda chamada da unidade ao host passa pela membrana (seção 2.1).
4. Cada passagem gera um **carimbo** na base: `lamport`, `origem`, `encaixe`,
   `ocupante`, `combustivel_usado`, `folga`, `resultado`
   (`ok` / `quebra:<motivo>` / `nao-ligado`).

### 5.1 Quebra, contador e degradação

- Quebras do substrato: **trap**, **combustível esgotado**, **tempo excedido**
  (epoch).
- Quebra de comportamento: dada pelo **verificador** (seção 5.2), se houver um.
- **Contador da unidade, no V1:** média móvel exponencial de `+1` por passagem
  ok e `−1` por quebra, por encaixe ocupado. Valor inicial 0. Uma unidade
  parada não perde contador (o tempo é o uso).
- Abaixo do limiar (−0,5), a unidade **degrada** naquele encaixe: sai do posto
  e fica **latente**, ainda disponível para outros encaixes. A regra da seção 4
  roda de novo **sem reiniciar o host**, e o raio sobe.
- Uma latente volta a ser candidata no posto em dois casos, ambos derivados do
  log (nada novo é gravado):
  - **contexto mudou:** o ocupante de `verificar` que julga o posto mudou de
    hash. O contador dela ali recomeça em 0. Os postos dos próprios juízes não
    têm quem os julgue e ficam de fora;
  - **último recurso:** se sem ela o encaixe ficaria não ligado, é tentada com
    **metade do combustível** da chamada padrão. Se acerta, o contador sobe
    pela média móvel; só volta a titular quando sai da faixa latente.

### 5.2 Verificador e confirmador são encaixes

- `kernelzgate:nucleo/verificar`: recebe `(encaixe, entrada, saida)` e devolve
  `folga: f32` em [0, 1] ou `quebra(motivo)`. Sem ocupante, a folga é 1,0 e só
  valem as quebras do substrato.
- `kernelzgate:nucleo/confirmar`: recebe um pedido de efeito irreversível e
  devolve sim ou não. Sem ocupante, o efeito irreversível fica `nao-ligado`.

### 5.3 Fim genérico

- **Recorrência:** para cada entrada, o host calcula a assinatura no nível 0
  (mesmo emissor) e no nível 1 (mesmo tipo de pedido) com o primitivo.
- Recorrência = fração das assinaturas vistas na janela anterior que voltaram
  na janela atual (janela configurável; o padrão é 100 entradas).
- **Atribuição:** se a recorrência cai mais que 20% entre janelas, para cada
  entrada que não voltou o host junta os carimbos `ok` dela (os das passagens
  julgadas; os do verificador e do confirmador não são julgados e ficam de fora):
  - folgas diferentes: −1 só na passagem de **menor folga** (empate exato na
    menor: todas as empatadas), carimbado `quebra:nao-voltou`;
  - folgas todas iguais (por exemplo, sem verificador) ou uma passagem só:
    ninguém é descontado e o host grava `desconhecido:atribuicao`.

  Os dois carimbos levam a `origem` da entrada que não voltou.

## 6. Multisite

- Instância = pasta com `unidades/` + base própria. Uma instância nunca lê a
  base de outra.
- Rodar 1 ou N instâncias segue a mesma regra. Atualizar uma instância não
  depende do estado de outra.
- Uma instância pode conter outra (V2). No V1, basta não haver caso especial
  que impeça isso.

### 6.1 Deploy, retorno e reinício

`scripts/deploy.sh <destino-ssh | local> <pasta absoluta> [porta] [--servico]`
leva o `dist/` para `<pasta>/versoes/<hash>/`. Nada compila no destino, e não se
usa `sudo`.

- **Saúde:** `GET /saude` responde 200 com `{"instancias":[...]}`, as instâncias
  abertas.
- **Retorno:** a versão anterior fica em `versoes/`. Se a nova não responder
  `GET /saude` com 200 em 30 s (ou morrer antes), o host volta para a anterior e
  o deploy termina com erro; o log da que falhou fica em `host.falhou.log`. Há
  uma parada curta: a antiga é encerrada para a nova usar a porta.
- **Reinício:** `--servico` instala `kernelzgate-<porta>.service` (systemd do
  usuário). Os deploys seguintes na mesma pasta e porta passam por ele. Para
  subir no boot sem ninguém logado, rodar uma vez no destino
  `loginctl enable-linger`.
- **Requisitos do destino:** Linux x86-64 com glibc 2.34 ou mais nova, `bash` e
  coreutils/util-linux. Verificado em `ubuntu:24.04`, `ubuntu:22.04` e
  `debian:12` com `scripts/maquina-limpa.sh`.

## 7. Etapas e testes de falha

Cada etapa só termina com os testes dela passando. A coluna "falha se" vem da
tabela de critérios da premissa.

| Etapa | Entrega | Falha se… |
|---|---|---|
| E0 Esqueleto | host carrega um .wasm, chama uma função, aplica combustível e epoch | uma unidade em laço infinito não para por combustível; uma unidade consegue abrir um arquivo |
| E1 Base | base só-insert, dono por chave, replay | a unidade B grava numa chave de A; o replay não reconstrói o estado idêntico |
| E2 Primitivo | port do oráculo para Rust + incremental com parada antecipada | algum resultado diverge do oráculo; custos acima da seção 3 |
| E3 Encaixe | leitura do WIT → grafo, resolução por saliência, adaptador | o host referencia unidade por nome; C3a/C3b refeitos com componentes reais divergem do oráculo |
| E4 Laço | entrada HTTP, carimbo, contador, degradação e nova resolução | uma unidade que trapa não é substituída pela próxima candidata sem reiniciar o host |
| E5 Membrana | efeitos, confirmador e verificador como encaixes | um efeito irreversível acontece sem ocupante do confirmador |
| E6 Fim genérico | recorrência em dois níveis | a queda de recorrência não é percebida, ou não sobrevive ao reinício |
| E7 Multisite e deploy | duas instâncias no mesmo binário, script de release | atualizar uma instância depende da outra; o deploy em VPS limpa passa de 5 min de máquina |
| E8 Atribuição pela folga | desconto só na menor folga | desconta de mais de uma unidade numa cadeia 0,9 / 0,3 / 0,9; alguém perde contador sem verificador; `desconhecido:atribuicao` não aparece |
| E9 Latente volta | recomeço por troca de verificador e último recurso | trocar o verificador não devolve a latente; a única candidata, latente, vira `nao-ligado`; o último recurso usa mais que meio combustível |
| E10 Encaixe assíncrono | `async func` na entrada, nos encaixes e nos efeitos | unidade com função `async` em encaixe não roda; unidade síncrona não ocupa encaixe declarado `async`, ou o contrário; o replay de uma entrada com efeito `async` não reproduz; espera acima do limite não quebra com `tempo` |
| E11 Linhagem | manifesto assinado, ensaio isolado e herança de dados | herda assinada com outra chave, sem manifesto ou com `ler-estado` recusando; o ensaio executa efeito ou grava na base real; a versão antiga ainda grava; o replay anterior à herança não reproduz |
| E12 Máquina limpa | contêineres sem compilador, `GET /saude`, retorno e serviço do usuário | em `ubuntu:24.04`, `ubuntu:22.04` ou `debian:12`, do zero até `/saude` = 200 passa de 5 min; um binário que sai na inicialização deixa o host fora do ar; o host não volta depois de `systemctl --user restart` |

Unidades de teste: escritas em Rust (`cargo component`), mínimas e dentro de
`testes/unidades/`. Exemplos: `eco`, `soma`, `trapa`, `laco-infinito`,
`le-arquivo`, `verificador-rigido`, `verificador-que-aprova-tudo`,
`confirmador-sim`.

## 8. Fora do V1

Domínios (corretores, redes sociais), painel, kit de autoria de unidades,
leitura cruzada de bases, biblioteca compartilhada entre pessoas, instância
dentro de instância. Nenhuma decisão do V1 pode impedir esses itens.
