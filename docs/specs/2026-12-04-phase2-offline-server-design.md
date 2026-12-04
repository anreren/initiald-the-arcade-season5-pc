# Design: IDAC Season 5 Reimagined — Phase 2 (Embedded Offline Server: Events, Teams & Unlocks)

## 1. Intenção e Problema
O servidor embutido padrão do `wal_alls.dll` (`idac.rs`) foi feito apenas para permitir que o jogo dê boot e salve corridas básicas (baseado nos defaults offline do ARTEMiS para Season 2/3). Por isso, no **Season 5 (`310`)**:
- **Todos os eventos ficam desligados:** `battle_gift_event_master`, `round_event`, `stamp_info`, `collabo_id`, `timetrial_event` e `league_rewards` retornam vazios/0.
- **Time Releases ficam em `0`:** carros, pistas, capítulos, peças e gachas liberados por time release no Season 5 não aparecem.
- **Times não persistem:** `Team/CreateTeam` retorna `team_id: 0` e descarta o time ao sair.
- **Sem gerenciamento local de eventos/perfis:** não existe forma fácil de ativar eventos específicos ou alternar perfis sem um servidor externo.

**Objetivo da Fase 2:** Embutir um **servidor HTTP local inteligente em Rust dentro da própria `dxgi.dll`** (escutando em `127.0.0.1:18310`, zero processo externo!) que mantém 100% de compatibilidade com seu save atual (`saves/ta5/idac/1000000001.json`) e desbloqueia todas as features offline do Season 5.

## 2. Arquitetura (Proxy Enriquecedor Embutido na `dxgi.dll`)

```text
GameProject-Win64-Shipping.exe
   │  WAL_ALLS_TITLE_HOST = http://127.0.0.1:18310/310/
   ▼
Servidor HTTP Embutido na dxgi.dll (127.0.0.1:18310)
   ├── Intercepta e responde diretamente:
   │     • Boot/GetConfigData       → ativa eventos (Round, Stamp, Battle Gift, Collabo, League, TimeRelease)
   │     • Boot/getTimereleaseData  → libera menus, carros, pistas e capítulos de time release
   │     • Team/*                   → persistência real de times em Y:\idac\teams.json
   │     • Matching/*               → preparado para a Fase 3 (LAN Play)
   │
   └── Repassa ao wal_alls (127.0.0.1:<WAL_PORT+104>) e enriquece resposta:
         • User/GetData             → injeta team_info persistido + eventos ativos + bônus opcionais
         • Login/*, Factory/*, TimeTrial/*, Theory/*, Advertise/*, Log/*
           (preserva 100% do seu save atual sem risco de corromper JSON)
```

### Por que essa arquitetura?
1. **Zero servidor externo:** sobe automaticamente com o jogo dentro da `dxgi.dll`.
2. **Zero risco ao save atual:** reutiliza a lógica testada de `Factory/*`, `User/Save*`, `TimeTrial/*` e `Story` do `wal_alls`, sobrescrevendo/enriquecendo exatamente o que falta.
3. **Pronto para a Fase 3 (LAN Play):** como `domain_matching` aponta para `127.0.0.1:18310/310/initiald-matching/`, a Fase 3 conecta direto aqui.

## 3. Features da Fase 2 (`idac-server.toml`)
Arquivo de configuração simples em `%LOCALAPPDATA%\rea-initiald\idac-server.toml` (criado automaticamente):
- **Time Releases:** `timerelease_no` e `timerelease_avatar_gacha_no` configuráveis (padrão liberando conteúdo do Season 5).
- **Eventos Offline Ativos:**
  - `enable_stamp_event = true` (Play Stamp / Stamp Rally com recompensas ativas)
  - `enable_battle_gift_event = true` (Battle Gift ativo)
  - `enable_round_event = true` (Round Event com tabela de EXP e ranking local)
  - `collabo_id = 0` (seletor de evento Collabo do Season 5, ex.: MF Ghost / Touhou / etc.)
  - `enable_league_rewards = true`
- **Times Locais Persistentes (`Y:\idac\teams.json`):**
  - Criar time, escolher sticker, salvar nome/membros/pontos de time entre sessões.
- **Progressão Normal vs. Modo Sandbox (opcional):**
  - Padrão: progressão normal (você ganha carros, tickets e pontos jogando os eventos).
  - Opcional (`sandbox_free_tickets = false`): se ativar `true`, recarrega Full-Tune Tickets, Dress-up Tokens, Avatar Tokens e Cash automaticamente.

## 4. Verificação
- Testes unitários em Rust para o roteador HTTP, serialização de `GetConfigData`, persistência de `Team/*` e proxy transparente.
- Teste ao vivo no Season 5 verificando no `wal-alls.log` / `idac-reimagined.log` que `Boot/GetConfigData` é servido por `127.0.0.1:18310`, eventos aparecem ativos no jogo, e um time criado persiste após fechar e abrir o jogo.
