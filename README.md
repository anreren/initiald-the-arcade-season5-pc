# IDAC Season 5 Reimagined

Camada nativa de port para PC do **Initial D THE ARCADE Season 5** (inspirada no *Initial D3 Reimagined*).

## Fase 1 (Concluída)
- **Patches nativos na `IndRun.dll`** via proxy leve `dxgi.dll` (zero alteração em `E:\IDACS5\`):
  - **Fix da issue #23:** desativa os 3 bloqueios anti-tamper de meio de corrida (`+0x0e8a1`, `+0x1c54c`, `+0x2876f`).
  - **Física PC (`SteerBrake = 0%`):** elimina a perda artificial de velocidade ao esterçar (`+0x27345`), mantendo Turn Authority e Drift/Corner Grip em 100% (arcade puro sem filtro/delay no controle).

## Fase 2 (Concluída)
- **Servidor HTTP Offline Embutido na própria `dxgi.dll` (`127.0.0.1:18310`):** zero servidor externo, 100% compatível com seu save atual (`saves/ta5/idac/1000000001.json`).
- **Eventos e Time Releases do Season 5 liberados offline:** Stamp Rally, Battle Gift, Round Event, League Rewards, Time Releases (`timerelease_no = 99`) e seletor de Collabo via `%LOCALAPPDATA%\rea-initiald\idac-server.toml`.
- **Times Locais Persistentes (`Y:\idac\teams.json`):** crie seu time, escolha sticker e mantenha salvo entre sessões.
- **Modo Sandbox opcional:** `sandbox_free_tickets = false` por padrão (progressão normal); mude para `true` no `idac-server.toml` se quiser tickets e cash livres.

## Instalar / Desinstalar
```powershell
.\scripts\install.ps1
.\scripts\uninstall.ps1
```

## Próxima Fase
- **Fase 3:** LAN Play (Host/Join por IP local / Radmin / ZeroTier via `initiald-matching`) + empacotamento standalone de PC.
