# Atualização automática do PDV

Painel central (sem tenant): `Painel > PDV desktop > Atualizações`. O PDV consulta `GET {painel}/pdv-atualizacao/{plataforma}?versao=X.Y.Z`
(204 = em dia; 200 = JSON com versão, notas, url, tamanho, sha256, assinatura e `obrigatoria`), baixa o instalador, confere
tamanho + SHA-256 + assinatura Ed25519 do SHA-256 contra a chave pública embutida e só então instala.

## Uma vez
1. `php artisan pdv:atualizacao-chaves` no servidor. A pública vai no `.env` (`PDV_UPDATE_PUBLIC_KEY`) e na compilação do PDV. A privada fica
   num cofre; se estiver no `.env` do servidor (`PDV_UPDATE_PRIVATE_KEY`) o painel assina sozinho, senão cole a assinatura ao publicar.
2. Compile o PDV com `PDV_UPDATE_PUBLIC_KEY=<pública>` e `PDV_UPDATE_URL=https://<painel central>` (sem a pública, o build de release
   não atualiza: o PDV nunca instala o que não pode verificar).

## A cada versão
1. Suba a versão em `src-tauri/tauri.conf.json` e `src-tauri/Cargo.toml` (a tela e a comparação usam esse número).
2. `./node_modules/.bin/tauri build` e pegue o instalador (`.exe` NSIS ou `.msi` no Windows, `.AppImage` no Linux).
3. Publique no painel (formulário) ou, para arquivo grande, `php artisan pdv:publicar-versao <arquivo> <versão> <plataforma> --notas="..."`.
   `--obrigatoria` trava a venda até atualizar (só para correção grave). Desativar uma versão no painel a tira do ar.

## Como instala
- Windows: `.exe` roda com `/S /UPDATE`, `.msi` com `msiexec /qb`; o PDV fecha.
- Linux AppImage: troca o próprio arquivo (`$APPIMAGE`) e reabre. Outros formatos (.deb, .dmg) e execução fora de AppImage: o instalador é aberto e o operador conclui.
