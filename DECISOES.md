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

## Encaixe (E3)

- Encaixe = instância importada com funções. `wasi:*`, `base` e `efeito` são do
  host. Import de função solta torna a unidade não executável, com motivo.
- No grafo, o nome da interface não entra: o encaixe é só pela estrutura (nomes
  de funções, parâmetros, campos e casos são valores, abstraídos nos níveis 1+).
- Fecha no primeiro nível com similaridade ≥ 0,8 em que o adaptador se monta.
  Tipos declarados idênticos ligam direto, no nível 0.
- O adaptador é um plano executado pelo host sobre os valores, sem gerar wasm:
  renomeia, reordena, descarta o excedente e alarga números sem perda. `ok`
  continua `ok`; todo caso que a origem produz precisa de destino.
- Empate de nível e folga: menor hash.
- Encaixes do próprio host (`tratar-entrada`) exigem tipos idênticos (mesmos
  nomes e ordem; o nome da interface não importa). O host não adapta para si.
- Unidade só roda se todo encaixe tiver ocupante que também roda; dependência
  circular não roda. Uma unidade não ocupa o próprio encaixe.
- Funções `async`: ver a seção da E10.
- Cada passagem usa instância nova do ocupante, com o combustível que resta a
  quem chamou. Se o ocupante quebra, quem chamou é carimbado
  `quebra:dependencia`.
- A folga do carimbo é a do verificador (1,0 sem verificador), não a do encaixe.

## Contador, degradação e HTTP (E4)

- Posto = (quem pede, encaixe); o host é um dos que pedem. Contador por unidade
  em cada posto.
- Média móvel `c += 0,3·(±1 − c)`, começando em 0; latente se `c < −0,5`. Sem
  histórico, duas quebras; depois de muitos acertos, quatro.
- `quebra:dependencia` e `nao-ligado` não contam.
- Contadores não são gravados: saem dos carimbos do log.
- Escolha: menor nível, maior folga, titular (último ocupante), contador, hash.
  Candidata nova de mesmo fecho não tira a titular antes de ela degradar.
- A volta de uma latente está na seção da E9. Uma versão nova tem outro hash e
  começa do zero.
- HTTP só em 127.0.0.1, porta 8620 por padrão, uma entrada por vez em cada
  instância (ver E7). `x-emissor` e `x-tipo` são
  opcionais (`anonimo`, `geral`). Corpo até 256 KiB. 200 ok, 502 quebra,
  503 não ligado, 404, 413.

## Membrana (E5)

- O host classifica o efeito pelo tipo; tipo desconhecido é recusado. A unidade
  pode tornar um reversível irreversível (`reversivel=false`), nunca o inverso.
- `relogio` responde milissegundos desde 1970 em texto. `registrar-externo`
  acrescenta a carga e uma quebra de linha a `externo.log`; erro de disco
  derruba a chamada.
- Toda resposta de efeito vai para o log (`efeito`). No replay ela é devolvida
  na mesma ordem e nada sai do processo; o confirmador roda de novo.
- Verificador e confirmador têm orçamento próprio de combustível, não pedem
  efeitos e as passagens dentro deles não são julgadas.
- Confirmador que quebra vale "não". Verificador que quebra não reprova (folga
  1,0) e leva a quebra no próprio posto.
- O verificador recebe a carga e a saída na entrada; entre unidades, recebe os
  parâmetros e o resultado em JSON.
- Rejeição vira `quebra:verificador: <motivo>` (até 200 caracteres).
- O verificador julga depois de a unidade rodar: um efeito já feito não é
  desfeito. Quem barra efeito é o confirmador.

## Recorrência (E6)

- Assinatura = identidade do primitivo de um grafo de um nó (tipo do pedido,
  valor = emissor), nos níveis 0 e 1.
- Janelas sem sobreposição, por contagem de entradas. `config.json` da
  instância (`{"janela": n}`) muda o tamanho; a mudança vai para o log e as
  janelas recomeçam.
- Cada nível tem a sua taxa. Queda = taxa menor que 80% da taxa anterior do
  mesmo nível; a primeira comparação possível é na terceira janela.
- Atribuição: ver a seção da E8.

## Atribuição pela folga (E8)

- Os carimbos dos próprios juízes não entram na comparação: a folga 1,0 deles
  não é medida. Sem isso, um verificador que dá 0,9 a tudo faria todas as
  unidades "diferirem" dele e pagarem juntas.
- Passagens feitas por dependências **de um juiz** não são julgadas (folga 1,0)
  e entram na comparação como as outras.
- Uma passagem só conta como "todas iguais": não há com o que comparar.
- Consequência: um verificador que aprova tudo com a mesma folga não faz ninguém
  perder contador por recorrência, nem ele próprio. A recorrência só descobre
  quem errou se o verificador distinguir folgas.
- Os carimbos de atribuição levam a `origem` da entrada que não voltou. Por isso
  o replay delimita o bloco de uma entrada pela posição no log, não pela origem.
- `desconhecido:atribuicao` é gravado um por entrada, sem ocupante, no posto de
  entrada do host.

## Latente que volta (E9)

- O verificador "de antes" sai do último carimbo de julgamento no log; o "de
  agora" é o que a resolução escolhe na hora. Quem nunca viu verificador só
  considera mudança um que ainda não estava instalado.
- Trocar vale também por tirar o verificador: o posto deixa de ser julgado.
- O recomeço só se aplica a quem está latente. Contadores acima do limiar não
  mudam com a troca.
- O último recurso vale para qualquer posto, incluídos verificador e
  confirmador. Um confirmador latente e sozinho volta a ser consultado, com meio
  combustível; se quebrar, continua valendo "não".
- "Uma passagem por vez": a cada resolução, uma latente por posto, a de maior
  contador. Meio combustível = metade do padrão, ou menos se quem chamou já
  tiver menos. As dependências dela gastam desse mesmo meio.
- Memória e tempo do último recurso são os normais; o contrato só limita
  combustível.
- O motivo "(candidatas degradadas)" deixou de existir: degradada não deixa mais
  encaixe sem ligação.
- Limite conhecido: um verificador instalado **além** de outro que ficou latente
  (ou onde não havia nenhum) dá à latente uma tentativa; se ela quebrar pelo
  substrato antes de ele julgar algo, o contador segue de onde estava, em vez de
  recomeçar em 0, e ela continua latente.

## Funções assíncronas (E10)

- Quem decide como o import é atendido é o tipo que a unidade declarou; o
  ocupante é sempre chamado com `call_async`, que serve aos dois jeitos. Cada
  passagem continua numa instância (e num `Store`) nova, por isso um ocupante
  `async` serve a quem pede de forma síncrona.
- Pedidos `async` de uma mesma chamada (passagens e efeitos) atravessam o host um
  por vez, mesmo que a unidade os dispare juntos: o combustível fecha e o replay
  vê a mesma ordem. Há concorrência só do lado de dentro da unidade.
- Se a unidade dispara um pedido `async` e responde sem esperar por ele, o pedido
  pode ser abandonado no meio, sem carimbo.
- Uma exportação síncrona não pode esperar um import declarado `async` que
  demore: o substrato trapa. Quem declara um import `async` e quer esperar por
  ele deve ter a própria exportação `async`. Um ocupante que só calcula responde
  na hora e funciona dos dois jeitos.
- O limite de tempo é o de sempre (100 epochs de 10 ms) e o prazo no host é o
  dobro, 2 s por chamada: é o prazo que corta uma espera.
- Se o ocupante estoura o tempo, ele leva `quebra:tempo` e quem pediu,
  `quebra:dependencia`. Como os dois prazos correm juntos, às vezes quem pediu
  estoura antes e leva `quebra:tempo`, sem carimbo do ocupante. As duas formas
  são copiadas pelo replay, não reexecutadas.
- `wasi:clocks` continua parado em zero, mas `wait-for` espera de verdade.
- `base.gravar` e `base.ler` continuam síncronas: o contrato não pede `async`.

## Linhagem e herança (E11)

- Dados da linhagem ficam sob o `dono` da versão que os criou; herdar é passar a
  apontar para esse dono. Nada é copiado nem reescrito.
- Chave e assinatura em hexadecimal (ed25519, verificação estrita). O id não pode
  conter `|`. Não há comando para assinar: quem publica assina o texto por fora.
- Dois eventos: `linhagem` (fundação) e `ensaio` (cada versão seguinte). Quem é
  membro, o dono dos dados e quem grava saem só deles.
- A decisão é uma vez por hash, tomada antes da primeira entrada que vê o
  manifesto, e não muda: tirar ou trocar o manifesto depois não revoga. Para
  tentar de novo, outro binário (outro hash).
- Manifesto inválido ou à espera da anterior não é gravado; `kernelzgate estado`
  mostra o motivo.
- Um id só é fundado uma vez por instância.
- Só a versão que ainda grava pode passar os dados adiante. Uma segunda filha da
  mesma anterior fica com `a anterior já foi sucedida` e começa vazia. Não há
  como voltar para a versão antiga com direito de escrita.
- A versão sucedida continua lendo e continua candidata nos encaixes; só não
  grava. Como é a titular, pode seguir atendendo até sair de `unidades/`.
- Uma unidade que já tinha dados próprios sob o hash dela e depois herda deixa de
  enxergá-los.
- Ensaio: uma chamada nova de `ler-estado` por chave, cada uma com o orçamento
  padrão; para na primeira falha. O total cresce com o número de chaves. A cópia
  descartável contém só o retrato: dependências da unidade não veem os próprios
  dados ali.
- Se a versão nova não roda (encaixe sem ocupante) e há chaves a ensaiar, nada é
  gravado e o ensaio fica para depois.
- O replay não refaz o ensaio: aplica o resultado gravado.

## Multisite e deploy (E7)

- Um processo serve várias instâncias, uma linha de execução por instância.
- Instância que não abre responde 500 e é tentada de novo a cada pedido; o
  motivo vai para o log do host. Nome repetido continua impedindo a subida.
- Atualizar as unidades de uma instância não reinicia nada. Atualizar o binário
  reinicia o processo e, com ele, todas as instâncias dele; quem precisar
  separar usa um processo (pasta e porta) por instância.
- Deploy: pasta do usuário, `versoes/<hash>/`, sem sudo. Retorno e serviço
  vieram na E12.
- O artefato é Linux x86-64 ligado à glibc, gerado no Ubuntu 24.04.

## Máquina limpa, retorno e reinício (E12)

- Sem binário estático: o artefato exige glibc 2.34 e rodou em 2.35 (Ubuntu
  22.04), 2.36 (Debian 12) e 2.39. A versão mínima fica documentada.
- `/saude` é 200 sempre que o processo atende, mesmo com instância sem abrir; a
  lista diz quais abriram. O deploy não compara a lista com a da versão
  anterior: uma versão que sobe mas não abre instância nenhuma é aceita.
- `/saude` não passa pela fila das instâncias: uma presa não a segura, e ela não
  diz se uma instância está travada.
- Saudável = o processo novo escreveu `ouvindo em` e `/saude` deu 200. A
  primeira condição evita aceitar a resposta de outro processo na mesma porta.
- Nenhuma versão é apagada de `versoes/`. "A anterior" é a que o link
  `kernelzgate` apontava antes do deploy.
- Na primeira instalação com falha não há para onde voltar: nada fica no ar, e o
  serviço recém-criado é removido.
- Um serviço por porta; o nome leva a porta. O `ExecStart` expande
  `instancias/*/` a cada partida, então instância nova entra no próximo restart.
  Remover o serviço é manual (`systemctl --user disable --now`).
- O deploy não liga o linger sozinho: só avisa quando falta.
- Ao encerrar o processo antigo, o deploy espera o executável sumir de `/proc`,
  não `kill -0`: num contêiner sem init o morto fica zumbi. Depois de 10 s, usa
  `kill -9`.
- Máquina limpa: contêiner sem rede e sem compilador, deploy com destino
  `local`. A transferência por SSH foi ensaiada à parte, do Windows para a vps2.
