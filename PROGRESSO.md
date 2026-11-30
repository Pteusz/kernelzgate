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

## E2 — Primitivo (concluída)

Correspondência estrutural em níveis, portada de `oraculo/rodada6.py`.

Testes (`host/tests/e2_primitivo.rs`), 9/9 passando:

- mapeamentos, similaridade, nível e folga iguais aos do oráculo em cada par
  (casos C1 a C9, mais 60 grafos extras), rodando o oráculo na hora do teste;
- identidade (C1, C1b), C3a e C3b conforme `esperado4.json`;
- 5.000 nós: correspondência em 27 ms e identidade em 12 ms (limite 500 ms);
- cadeia de 100 mil nós: identidade em 0,37 s e correspondência em 0,83 s
  (limite 2 s);
- incremental igual ao recálculo completo.

Requer `python3` na máquina que roda os testes.

## E3 — Encaixe por slot e adaptador (concluída)

O host lê o WIT de cada componente como grafo, resolve cada import entre os
exports das outras unidades por saliência e gera o adaptador. Cada passagem por
um encaixe é carimbada.

Testes, 7/7 passando (`host/tests/e3_encaixe.rs` e `host/src/adaptador.rs`):

- com componentes reais, nível e folga do host iguais aos que o oráculo calcula
  para os mesmos grafos: idêntica no nível 0 (folga 1), com um elemento a mais
  no nível 0 (folga 0,677), renomeada e com outros inteiros no nível 2;
- as três são escolhidas nessa ordem, conforme são removidas, e o adaptador
  entrega os valores certos; sem nenhuma, o motivo fica visível;
- a quebra do ocupante não é atribuída a quem chamou;
- o código do host não menciona nenhuma unidade de teste;
- o adaptador reordena, renomeia e descarta; não estreita números nem aceita
  caso sem destino.

Com os mesmos componentes, exigindo similaridade 1,0, o oráculo não fecha a de
elemento a mais.

## E4 — Laço HTTP e degradação (concluída)

`kernelzgate servir <instancia>...` atende `POST /entrada/<instancia>` em
127.0.0.1; `kernelzgate estado <instancia>` mostra postos, contadores,
latentes e o que não roda.

Testes, 4/4 passando (`host/tests/e4_laco.rs` com o binário de verdade, e
`host/src/placar.rs`):

- a unidade que trapa é substituída pela candidata seguinte depois de duas
  quebras, sem reiniciar o host;
- o mesmo num encaixe entre unidades, sem descontar de quem chamou;
- o contador sobrevive ao reinício e o replay é idêntico;
- códigos 200, 404, 413, 502 e 503;
- a conta da média móvel e o limiar, só no posto onde houve quebra.

## E5 — Membrana (concluída)

Efeitos passam pelo host: `relogio` (reversível) e `registrar-externo`
(irreversível, só escreve em `externo.log` da instância). Verificador e
confirmador são encaixes do host ocupados por unidades.

Testes (`host/tests/e5_membrana.rs`), 6/6 passando:

- sem confirmador, o irreversível responde `nao-ligado` e nada é escrito, mesmo
  que a unidade o declare reversível;
- com confirmador, o efeito acontece uma vez; o confirmador não pede efeitos;
- o replay devolve as respostas gravadas e não repete a escrita externa;
- o verificador dá folga ou quebra, na entrada e entre unidades; quem é
  reprovado duas vezes perde o posto; verificador que trapa perde o dele.

## E6 — Recorrência e atribuição (concluída)

Assinaturas de cada entrada nos níveis 0 e 1, em janelas tiradas do log; quando
a recorrência cai, quem respondeu ao que não voltou perde contador.

Testes (`host/tests/e6_recorrencia.rs`), 4/4 passando:

- o verificador que aprova tudo degrada quando os emissores somem, mesmo com o
  host reiniciado no meio, e o replay é idêntico;
- quem volta não custa nada; queda de exatamente 20% não conta;
- a troca do tipo de pedido derruba os dois níveis;
- a janela padrão é 100.

## E7 — Multisite e deploy (concluída; "VPS limpa" só em parte)

Várias instâncias no mesmo processo, cada uma com a sua pasta, base e fila.
`scripts/release.sh` compila uma vez, testa o próprio arquivo de `dist/` e grava
o sha256; `scripts/deploy.sh` envia esse arquivo, confere o hash e sobe, sem
compilar no destino.

Testes (`host/tests/e7_multisite.rs`), 2/2 passando:

- uma instância com `config.json` inválido não impede a outra de subir nem de ser
  atualizada, e volta sem reiniciar o host depois de consertada;
- unidades, contadores e dados de uma não aparecem na outra; replay das duas;
- um pedido que não termina de chegar numa não segura a outra.

Release na vps2: 42 testes passando contra o artefato.

Deploy ensaiado do Windows para a vps2, pasta descartável: 20 s na instalação e
22 s na atualização com duas instâncias (envio de 37 MB incluído), limite 5 min.
**Não verificado:** VPS limpa. A vps2 é a própria máquina de compilação, e não
houve sudo nem contêiner para simular uma vazia.

## E8 — Atribuição pela folga (concluída)

Quando a recorrência cai, só a passagem de menor folga paga; sem folgas
diferentes, ninguém paga e fica `desconhecido:atribuicao`.

Testes (`host/tests/e8_atribuicao.rs` 2/2 e um em `host/src/recorrencia.rs`):

- cadeia de três unidades com folgas 0,9 / 0,3 / 0,9: dez descontos, todos na do
  meio; as outras e o verificador não perdem contador; replay idêntico;
- sem verificador: nenhum desconto, dez carimbos desconhecidos com a origem;
- empate exato na menor desconta de todas as empatadas (só no teste da função).

Os testes da E6 mudaram: o verificador que aprova tudo **não degrada mais**.

Total: 45 testes passando.

## E9 — A latente volta quando o contexto muda (concluída)

Trocar o verificador zera o contador das latentes dos postos julgados. Sem outra
candidata, a latente é tentada com meio combustível.

Testes (`host/tests/e9_latente.rs`, 5/5):

- troca do verificador: a latente volta com contador 0, um acerto vale 0,3, o
  mesmo depois de reabrir, replay idêntico;
- única candidata latente no posto do host, num encaixe entre unidades e no
  posto do verificador: é tentada em vez de `nao-ligado`;
- laço infinito latente: gasta no máximo 25 milhões de combustível, contra 50
  milhões antes de degradar.

Testes da E4, E5 e E7 mudaram onde esperavam `503`/`nao-ligado` para uma latente
sozinha.

Total: 50 testes passando.

## E10 — Encaixe assíncrono (concluída)

`async func` vale na entrada, em qualquer encaixe e em `efeito.pedir`, nos dois
sentidos entre unidades síncronas e assíncronas.

Testes (`host/tests/e10_assincrono.rs`, 4/4):

- unidade síncrona num encaixe declarado `async`, com dois pedidos juntos; a
  quebra dela vira `dependencia` para quem pediu; replay idêntico;
- unidade `async` num encaixe `async` e num encaixe síncrono;
- efeito `async`: sem confirmador, aprovado e recusado por um confirmador
  `async`, e `relogio`; o replay reproduz as respostas sem repetir o efeito;
- 400 ms de espera gastam o mesmo combustível que 1 ms; 8 s de espera, na unidade
  ou no ocupante, quebram com `tempo`.

Unidades novas: `dobrador`, `dobrador-lento`, `pede-dobro`,
`entrada-assincrona`, `confirmador-lento`.

Total: 54 testes passando.

## E11 — Linhagem e herança de dados (concluída)

Uma versão nova herda a base da anterior com manifesto assinado pela mesma chave
e ensaio isolado aprovado (interface opcional `estado`).

Testes (`host/tests/e11_linhagem.rs`, 8/8):

- herança: a versão nova lê e grava as chaves; a antiga lê e recebe
  `fora-do-namespace` ao gravar, também depois de reabrir; replay inteiro e até
  antes da herança;
- outra chave, ou sem manifesto: não herda;
- assinatura adulterada: sem linhagem, motivo visível;
- `ler-estado` recusa uma chave: convivem, motivo no log;
- ensaio que pede efeitos e grava: efeitos recusados, nada na base nem no
  arquivo externo;
- ensaio em laço: falha pelo orçamento;
- sem `estado`: herda só se não havia chave;
- anterior já sucedida: não passa os dados de novo.

Unidades novas: `guarda-nova`, `guarda-recusa`, `guarda-sem-estado`,
`guarda-curiosa` (a versão 1 é a `anotador`).

Total: 62 testes passando.

## E12 — Máquina limpa, retorno e reinício (concluída)

`GET /saude`, volta automática para a versão anterior, serviço systemd do
usuário opcional (`--servico`) e `scripts/maquina-limpa.sh`.

Testes (`host/tests/e12_deploy.rs`, 5/5, com o deploy de verdade):

- `/saude` lista só as instâncias abertas, e passa a listar a consertada;
- binário que sai na inicialização: a versão anterior volta;
- binário que não responde: volta depois de 30 s;
- primeira instalação com defeito: nada fica no ar;
- com serviço: volta depois de `systemctl --user restart`, e o retorno também
  funciona.

Contêineres sem rede e sem compilador (Docker sem root na vps2), do download da
imagem até `/saude` = 200, limite de 300 s:

| Imagem | glibc | Tempo |
|---|---|---|
| `ubuntu:24.04` | 2.39 | 7,8 s |
| `ubuntu:22.04` | 2.35 | 8,0 s |
| `debian:12` | 2.36 | 8,5 s |

Nos três, uma unidade respondeu uma entrada e o binário defeituoso devolveu a
versão anterior. A primeira rodada achou um defeito: sem init, o deploy esperava
para sempre o processo antigo (zumbi); corrigido.

Deploy com `--servico` do Windows para a vps2 por SSH, pasta descartável: 22 s;
o host voltou depois do restart. Serviço e pasta removidos.

Na vps2 foi instalado o Docker sem root para o usuário `pteuz` (o `uidmap` foi
instalado pelo dono da máquina).

**Não verificado:** reboot de verdade da máquina; transferência por SSH para uma
máquina limpa (nos contêineres o destino é `local`).

Total: 67 testes passando.
