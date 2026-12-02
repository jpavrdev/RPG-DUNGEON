# Reino Pixel

Jogo de aventura 2D em **pixel art**, com **câmera de cima para baixo** (estilo
Stardew Valley) e elementos de plataforma clássicos (moedas para coletar),
feito em **Rust** com a biblioteca [macroquad](https://github.com/not-void/macroquad).

## Como rodar

```bash
cd reino-pixel
cargo run
```

A primeira compilação baixa e compila as dependências (pode levar alguns
minutos). Nas seguintes é bem mais rápido.

## Controles

Ao abrir, o jogo mostra a **tela de título**: qualquer tecla abre o menu
inicial com *Carregar Jogo*, *Novo Jogo*, *Configurações* e *Sair*. Em *Novo
Jogo*, depois de escolher o slot, você escolhe a **raça** do personagem
(Humano, Anão, Elfo, Bárbaro ou Besta; "???" ainda está bloqueado).

| Tecla | Ação |
| --- | --- |
| `WASD` ou setas | Mover o personagem; navegar nos menus |
| `E` ou `Espaço` | Falar com o NPC / avançar o diálogo |
| `Enter` ou `Esc` | Abrir o **menu** (pausa): salvar, carregar, novo jogo, inventário, personagem, essências, configurações, sair |
| `Enter` ou `E` | Confirmar a opção / usar o item selecionado |
| `Esc` | Voltar / fechar a tela |
| `A/D` ou `←`/`→` | Na tela de **Personagem**, trocar entre os espaços (esquerda) e os itens (direita); `Enter`/`E` equipa o item marcado ou esvazia o espaço marcado |
| `F11` ou Menu → **Configurações** | Alternar entre janela e tela cheia (preferência guardada em `saves/settings.txt`) |

A janela pode ser redimensionada ou maximizada: o cenário é ampliado em uma
escala inteira que preenche a janela (de 2× a 8×, sempre com pelo menos 320×180
pixels de mundo visíveis) e as telas de interface redistribuem o espaço extra.

No **combate**, `W/S` ou setas escolhem entre *Atacar*, *Item* e *Fugir*, e
`Enter`/`E` confirma.

## O que já tem nesta versão

- **Tela de título** ao abrir o jogo: nome em letras de pixel art sobre uma
  sala de masmorra desenhada por código (tijolos, pilares, arco com fogo
  animado, brasas e uma criatura de olhos acesos). Depois de "Pressione
  qualquer tecla", o menu inicial oferece *Carregar Jogo*, *Novo Jogo*,
  *Configurações* e *Sair*.
- **Escolha de raça** ao iniciar um jogo novo, em cartões com retrato:
  Humano (equilibrado), Anão (+vida, +defesa), Elfo (+mental, +habilidade),
  Bárbaro (+ataque, +vida, com retrato pixel art próprio: machado, faixa de
  couro e saia de pele) e Besta (instintos); "???" fica bloqueado. A raça
  define a ficha inicial e dá bônus permanentes nos atributos, e nunca pode
  ser mudada.
- **Configurações** (tela cheia) guardadas em `saves/settings.txt`.
- Mapa em tiles de **40 × 26** com grama, flores, trilha de terra, areia,
  lago com água animada, árvores, arbustos, pedras, casa (telhado, paredes,
  porta e janelas) e cerca.
- **Câmera** que segue o jogador com suavização, respeitando os limites do mapa.
- Personagem com **animação de caminhada** nas quatro direções.
- **Colisão** com tiles sólidos (água, árvores, casa, cerca etc.) e com o corpo
  dos NPCs, com deslizamento suave ao encostar nas laterais.
- **8 moedas** coletáveis com giro, flutuação e partículas ao pegar.
- **NPC** (Vô Bento) com indicador de "!", caixa de diálogo e uma **missão**
  em três estados: antes de aceitar, em andamento e concluída. Ao concluir,
  o personagem recebe um item de recompensa.
- **Santo Anselmo**, ao lado da casa: o único que remove uma **essência
  equipada**, por 200 moedas cada. Fala com ele (E) para abrir o ritual.
- **Essências** com bônus permanente (Menu → Essências): cada tipo dá um bônus
  diferente (Slime: +3 vida máxima, +1 defesa). Quando uma dropa, o jogo
  pergunta se quer equipar; equipada, só o Santo desfaz.
- **Inimigo Slime** vagando pela vila (embaixo da casa). Encostar nele inicia um
  **combate por turnos** com investida, flash, corte e número de dano animados.
  Ações: atacar, usar item (consumíveis) e fugir. Vencendo, o herói ganha XP
  (sobe de nível a cada 100 por nível), moedas e, **raramente**, a **essência**
  do monstro (ver *Regras de projeto*), que fica registrada no banco. Derrotado,
  acorda na vila com a vida cheia.
- **Menu de pausa** (Enter/Esc) com *Salvar jogo*, *Carregar jogo*, *Novo jogo*,
  *Inventário*, *Personagem*, *Essências*, *Configurações* e *Sair do jogo*.
- **Inventário** (tabela no banco) com descrição dos itens e uso de
  consumíveis (poções e maçãs curam vida).
- **Tela de Personagem com equipamentos**: à esquerda os 8 espaços (Elmo,
  Peitoral, Luvas, Botas, Calça, Arma mão esquerda, Arma mão direita, Anéis),
  à direita os itens equipáveis da mochila e, no centro, os atributos
  **Físico, Mental, Habilidade, Item Level e Overall Combat Index** (este
  último = Físico + Mental + Habilidade + Item Level / 4), todos vindos do
  nível e dos itens equipados, com a prévia `(NEW +x)` do que muda ao
  equipar ou remover o item marcado. Mostra também ataque, defesa, moedas,
  missões, tempo de jogo e as **Essências Obtidas** com rank.
- **8 slots de salvamento** (`saves/slot_1.db` ... `slot_8.db`, um banco SQLite
  por slot). "Salvar jogo", "Carregar jogo" e "Novo jogo" abrem a mesma grade
  de slots, mostrando nome, nível, moedas, tempo de jogo e data de cada save;
  sobrescrever, carregar e apagar pedem confirmação. O jogo abre no save mais
  recente; salvando em outro slot, passa a morar nele. Autosave a cada 3 s no
  slot atual e salvamento ao sair pelo menu. Bancos de versões anteriores são
  migrados sozinhos (o antigo `reino_pixel.db` vira o slot 1).
- HUD com contador de moedas, vida, dicas de controle e aviso de missão.
- Toda a arte é gerada por código: **não há arquivos de imagem** no projeto.

## Estrutura do projeto

```
reino-pixel/
├── Cargo.toml
├── saves/                  # criado pelo jogo: slot_1.db ... slot_8.db
├── tools/
│   ├── gerar_mapa.py       # gera o mapa ASCII (opcional, só para editar)
│   ├── gerar_barbaro.py    # retrato pixel art do bárbaro (24x32), com validação
│   └── inspecionar_banco.py# mostra o conteúdo do banco
└── src/
    ├── main.rs             # loop principal, moedas, partículas, HUD, diálogo e telas
    ├── title.rs            # tela de título: arte do nome e sala de masmorra animada
    ├── race.rs             # raças: ficha inicial, bônus e tela de escolha
    ├── settings.rs         # configurações globais (tela cheia)
    ├── combat.rs           # combate por turnos: roteiro de ações, animações e recompensas
    ├── enemy.rs            # inimigos do mapa (tipos, vaga, colisão, reaparecimento)
    ├── ui.rs               # menu, inventário, ficha de personagem e helpers de texto
    ├── db.rs               # tabelas e consultas SQLite (personagem, NPCs, moedas, itens)
    ├── sprites.rs          # sprites em texto (1 char = 1 pixel) e tiles procedurais
    ├── map.rs              # mapa ASCII, colisão e desenho do chão
    ├── player.rs           # movimento, animação e colisão do jogador
    ├── npc.rs              # NPC, falas e estados da missão
    └── camera.rs           # câmera que segue o jogador
```

## Regras de projeto

Decisões que devem ser mantidas em mudanças futuras. Cada uma está implementada
em uma função própria, com testes.

| Regra | Onde | Detalhe |
| --- | --- | --- |
| **Taxa de drop de essência** | `essence_drop_chance` em `src/enemy.rs` | Extremamente baixa, e menor quanto maior o nível do monstro: **5% no nível 1**, caindo pela metade a cada nível (2,5% no 2, 1,25% no 3, 0,625% no 4, 0,3125% no 5...). A chance aparece no cabeçalho do inimigo durante o combate. |
| **Rank de essência** | `essence_rank` em `src/enemy.rs` | Sobe a cada 3 essências do mesmo tipo (1 a 3: rank 1; 4 a 6: rank 2...). |
| **Cada essência dá um bônus diferente** | catálogo `ESSENCES` em `src/enemy.rs` | A essência do Slime dá +3 de vida máxima e +1 de defesa enquanto estiver equipada. O bônus entra nos atributos da ficha, no ataque, na defesa e na vida máxima do combate. **O efeito não é revelado antes de equipar**: não aparece no prompt do drop nem na confirmação; só depois de equipada (ficha, menu Essências e mensagem "equipada: ..."). |
| **Equipar uma essência é permanente** | tabela `player_essence_equipped`; `SANTO_REMOVAL_PRICE` em `src/npc.rs` | Ao dropar, o jogo pergunta se quer equipar, sem dizer o efeito. Equipada, não sai mais pela ficha: só o **Santo Anselmo** remove, cobrando **200 moedas** por essência, e o bônus se perde. Escolhas têm consequências. |
| **A raça é para sempre** | catálogo `RACES` em `src/race.rs`; coluna `player.race` | Escolhida ao criar o jogo, define a ficha inicial e bônus de atributos. Não existe troca de raça depois. |
| **Sem dicas de controles na tela** | interface | O jogo não mostra textos como "WASD / setas", "E: falar" etc. Só prompts funcionais das confirmações. |

## Banco de dados (SQLite)

Cada slot de salvamento é um arquivo SQLite próprio em `saves/` (`slot_1.db` a
`slot_8.db`), criado automaticamente quando é usado. Apague um arquivo para
esvaziar aquele slot. Para espiar o conteúdo de um save:
`python tools/inspecionar_banco.py saves/slot_1.db` (ou abra o arquivo no
[DB Browser for SQLite](https://sqlitebrowser.org/)).

| Tabela | O que guarda |
| --- | --- |
| `player` | Personagem principal: `name`, `race`, `pos_x`, `pos_y`, `direction`, `coins` e a ficha de RPG (`level`, `xp`, `hp`, `max_hp`, `attack`, `defense`, `playtime_sec`). Existe um único registro (`id = 1`). |
| `npc` | NPCs: `key` (identificador estável usado no código), `name`, `tile_x`, `tile_y` e `quest_state`. |
| `collected_coin` | Moedas já coletadas, por tile, para não reaparecerem ao carregar o jogo. |
| `item` | Catálogo de itens: `key`, `name`, `description`, `kind` (`consumable`, `weapon`, `armor`, `quest`), `effect` (ex.: `heal:10`), `price` e os atributos de equipamento `slot`, `item_level`, `physical`, `mental`, `ability`. O catálogo vive no código (`ITEM_CATALOG` em `src/db.rs`) e é espelhado no banco a cada inicialização. |
| `player_item` | Inventário: `player_id`, `item_key` e `quantity`. |
| `equipment` | Item equipado em cada espaço: `player_id`, `slot` e `item_key`. |
| `player_essence` | Essências de monstros coletadas: `player_id`, `essence_key` e `count`. O rank exibido sobe a cada 3 essências do mesmo tipo. |
| `player_essence_equipped` | Essências equipadas (escolha permanente): `player_id`, `essence_key` e `equipped_at`. Só o ritual do Santo remove. |

Colunas criadas depois da primeira versão (a ficha de RPG, os atributos dos
itens) e as tabelas novas são adicionadas automaticamente a bancos antigos,
sem perder o progresso; nesses casos o personagem existente também recebe o
kit inicial e as peças de equipamento básicas.

### Estado da missão (`npc.quest_state`)

| Valor | Quando | O NPC... |
| --- | --- | --- |
| `NULL` | NPC sem missão | — |
| `not_started` | Antes de falar com ele | mostra `!` e conta a história; ao fechar o diálogo a missão é aceita |
| `in_progress` | Missão aceita | cobra as moedas que faltam; mostra `!` quando você já tem todas |
| `completed` | Após entregar as moedas | só agradece; o personagem recebe o **Amuleto do Vale** |

A transição é gravada no banco no momento em que o diálogo termina.

## Como editar o mapa

O mapa fica na constante `MAP` em `src/map.rs`, uma string por linha.
Legenda:

| Símbolo | Tile |
| --- | --- |
| `.` | grama |
| `,` | flores |
| `#` | trilha de terra |
| `s` | areia |
| `~` | água (sólida) |
| `T` | árvore (sólida) |
| `b` | arbusto (sólido) |
| `o` | pedra (sólida) |
| `R` | telhado (sólido) |
| `H` | parede (sólida) |
| `D` | porta (sólida) |
| `W` | janela (sólida) |
| `f` | cerca (sólida) |
| `C` | moeda |
| `P` | posição inicial do jogador |
| `N` | posição do NPC |

Todas as linhas precisam ter o mesmo comprimento. Se quiser, use
`python tools/gerar_mapa.py` para gerar um mapa novo no mesmo formato.

## Próximos passos

- Loja e mais itens (compras com as moedas)
- Mais inimigos (catálogo em `src/enemy.rs`) e habilidades de combate
- Interior da casa (trocar de mapa ao entrar na porta)
- Mais NPCs e missões cadastrados no banco
- Som e música
