# Guia do Pier

[English](guide.md) · **Português** · [Voltar ao README](../README.pt-BR.md)

## Recursos

- **Apps:** apps fixados e abertos, com ampliação, reordenação por arrastar, lista de janelas e bolinhas de contagem.
- **Barra personalizável:** coloque a dock em qualquer borda da tela, deixe-a no tamanho dos ícones ou de ponta a ponta e escolha o tamanho dos ícones, o material e a cor de destaque.
- **Widgets:** player de mídia, GitHub (revisões, pull requests, commits, contribuições), sistema (rede, volume, Bluetooth, bateria, relógio, mostrar a área de trabalho, uso do sistema, notificações no Linux (dunst ou o servidor nativo do desktop, com o hook do dunst adicionado automaticamente), no macOS e no Windows, e, só no Windows, Não incomodar, layout do teclado e bandeja), clima, mercado (ações, FIIs e cripto), lembretes salvos em Documentos, agenda, Pomodoro, uso de IA, Git (branch e mudanças não commitadas dos repositórios que você adicionar), portas locais (abrir ou encerrar os servidores escutando na sua máquina) e pipeline (o último run do GitHub Actions do seu repositório).
- **Grupos de widgets:** arraste um widget sobre outro e segure até o contorno ficar sólido para juntar os dois num cartão 2×2. Clique no cartão para abrir todos os widgets num painel só, e gerencie os grupos em **Configurações** > **Widgets**.
- **Pastas de apps:** arraste um app fixado sobre outro e segure até o contorno ficar sólido para guardar os dois numa pasta. Clique nela para abrir os apps e renomeie no próprio painel.
- **GitHub num relance:** as contagens de pull requests e revisões podem aparecer com ícone ou com rótulo de texto, visíveis sem passar o mouse.
- **Agentes de IA:** as sessões do Claude Code, Codex, opencode e Gemini CLI num relance, e um clique leva ao terminal ou à IDE que a iniciou. O Clawd ou um Pokémon podem andar pela dock enquanto uma sessão roda, e um som de notificação do sistema pode tocar quando uma delas pede permissão (em silêncio com o Não incomodar ligado).
- **E mais:** atalhos de teclado editáveis para cada app, atualização com um clique e interface em português, inglês e turco.

## Instalação

Baixe o instalador da sua plataforma na [versão mais recente](https://github.com/morfhq/pier-dock/releases/latest).

| Plataforma | Arquivo | Observações |
| --- | --- | --- |
| Windows 10 e 11 | `Pier_x.y.z_x64-setup.exe` | Instala em `%LOCALAPPDATA%\Pier`, sem pedir administrador. |
| macOS 12 ou mais recente | `Pier_x.y.z_universal.dmg` | Roda nativamente em Macs com Apple Silicon e Intel. |
| Linux (GNOME 45 a 51, KDE Plasma 6, Hyprland e Omarchy) | `install.sh` (recomendado), `Pier_x.y.z_amd64.deb` ou `Pier_x.y.z_amd64.AppImage` | O instalador configura o AppImage, o comando e a entrada no menu, sem sudo ou FUSE. Instale o `.deb` com `sudo apt install ./Pier_x.y.z_amd64.deb`, ou torne o AppImage executável com `chmod +x` e rode-o. No KDE Plasma e no Hyprland não é preciso mais nada; no GNOME, instale a extensão pelas configurações do Pier. |

#### Instalador para Linux

Execute este comando com seu usuário normal:

```sh
curl -fsSL https://github.com/morfhq/pier-dock/releases/latest/download/install.sh | sh
```

Ou baixe `install.sh` da última release e execute o arquivo localmente:

```sh
sh ~/Downloads/install.sh
```

Ele baixa o AppImage x86_64 mais recente, verifica o checksum SHA-256 e instala o Pier em `~/.local/share/pier`, com ícone, entrada no menu de aplicativos e comando `~/.local/bin/pier`. Não é preciso configurar permissões de execução nem o FUSE. O comando funciona no terminal se `~/.local/bin` estiver no `PATH`; a entrada no menu funciona independentemente disso. O download precisa de `curl` ou `wget` e `sha256sum`.

Para instalar sem internet, baixe também o AppImage:

```sh
sh ~/Downloads/install.sh --appimage ~/Downloads/Pier_x.y.z_amd64.AppImage
```

Feche o Pier antes de reinstalar ou remover. Para desinstalar mantendo suas configurações:

```sh
sh ~/Downloads/install.sh --uninstall
```

O instalador respeita `XDG_DATA_HOME` e `XDG_BIN_HOME`; use os mesmos valores ao desinstalar. As atualizações automáticas continuam disponíveis. Extrair o AppImage ao abrir evita o FUSE, mas aumenta o tempo de inicialização e precisa de espaço temporário em disco.

O instalador não usa o gerenciador de pacotes da distro, mas o aplicativo não roda em todo sistema Linux. As builds oficiais exigem **x86_64 e glibc 2.35 ou mais recente** (compiladas no Ubuntu 22.04), sessão gráfica e bibliotecas de sistema e vídeo compatíveis. O ambiente musl do Alpine e uma instalação padrão do NixOS precisam de suporte de compatibilidade separado. Ainda não há build para Linux ARM. As limitações descritas nas [notas sobre Linux](#linux) continuam valendo, incluindo a extensão do GNOME.

### Primeira abertura

Na primeira vez, o Pier abre as **Configurações** e começa um tour curto pela dock e pelas configurações de verdade: um brilho vermelho vai de um controle ao outro, trocando de aba e rolando a tela por você, com uma frase sobre o que fazer ali. Fazer a ação avança o tour, e **Avançar** também funciona sempre; enquanto ele roda, só o controle que brilha e os botões do tour respondem. O tour começa pelo que o seu sistema precisa (inclusive se o Pier substitui a barra de tarefas, o Dash, o painel do Plasma ou o Dock) e passa pelos apps e pelo fundo da dock, por fixar um app, pôr um widget, a posição da dock, as permissões no macOS, os atalhos (clique no destacado e aperte uma nova combinação para trocar) e o lançador de apps, que pode ter um atalho próprio (no KDE Plasma o tour também aponta **Usar no lugar do KRunner**, que fica desligado até você ligar). A dock do Pier fica à mostra durante todo o tour. No macOS o Dock do sistema some enquanto isso, e volta no fim se você não escolher substituí-lo. O tour nunca muda uma configuração sozinho. **Pular**, **Concluir**, `Esc` ou fechar as **Configurações** o encerra, e dá para revê-lo em **Configurações** > **Geral**. Com menos movimento ou **Reduzir efeitos visuais**, o brilho vira um anel parado. Se ainda faltar configurar algo (a extensão do GNOME ou a Acessibilidade do macOS), aparece um aviso nas **Configurações** e um ponto âmbar no lançador de apps.

Passe o mouse ou foque no indicador para ver o que precisa de atenção e ative-o para abrir as Configurações. O painel de som também mostra os atalhos de rolagem e clique direito da dock.

Os instaladores ainda não têm assinatura de código, então o sistema avisa na primeira vez que você abre o Pier. A [política de assinatura de código](https://www.pierdock.dev/pt-br/code-signing-policy) explica como as versões para Windows serão assinadas.

- **Windows:** quando o SmartScreen aparecer, clique em **Mais informações** e depois em **Executar assim mesmo**.
- **macOS:** arraste o Pier para **Aplicativos** e abra. Quando o macOS disser que não pôde verificar o app, vá em **Ajustes do Sistema** > **Privacidade e Segurança** e clique em **Abrir Mesmo Assim**. Se preferir, rode `xattr -dr com.apple.quarantine /Applications/Pier.app` no Terminal.
- **Linux:** no GNOME, abra as configurações do Pier, clique em **Instalar extensão** e depois encerre a sessão e entre de novo. A extensão permite que o Pier veja e foque janelas, reserve espaço na tela, desenhe o vidro atrás da dock e dos painéis, esconda o Dash, mostre a área de trabalho e registre os atalhos. No KDE Plasma não há nada para instalar: numa sessão X11 a dock lista as janelas, reserva o espaço na tela e aplica o blur do KWin.

### Atualizações

O Pier procura atualizações logo depois de abrir e a cada 12 horas, e nunca reinicia sozinho. Quando houver uma versão nova, aparece um ponto no lançador de apps. Clique nele (ou em **Atualizar para x.y.z** no menu da bandeja) e depois em **Instalar e reiniciar** em **Configurações** > **Geral**. Para parar de procurar, desligue **Procurar atualizações automaticamente** ali.

A atualização pelo app funciona com o instalador do Windows, com o app do macOS e com o AppImage (incluindo instalações feitas com o `install.sh`). Se você instalou o pacote `.deb`, baixe e instale cada versão nova pela página de releases.

## Uso

- **Clique** num app para abri-lo ou focá-lo (no app ativo, minimiza; com várias janelas, alterna entre elas). **Shift+clique** abre uma nova instância.
- **Clique com o botão direito** num app para ver as janelas, fixá-lo ou desafixá-lo ou fechá-lo. No fundo da dock, abre as configurações ou sai.
- **Clique** num separador para abrir o menu de remoção; ele também pode ser acessado pelo teclado.
- **Arraste** os apps fixados para reordená-los. Para fixar um app, solte-o na dock ou adicione-o em **Configurações** > **Apps**.
- **Clique** num widget para abrir o painel. No volume, role para ajustar e clique com o botão direito para silenciar.
- **Role** sobre a dock para ir ao próximo perfil ou ao anterior, um de cada vez. Cada perfil tem seus próprios apps fixados, widgets, grupos, ordem e cor de destaque. Crie e edite perfis em **Configurações** > **Perfis**. Com a dock em todos os monitores, você também pode definir ali um perfil para cada monitor.
- **Arraste** um widget sobre outro, ou sobre um cartão de grupo, e segure até o contorno ficar sólido para criar ou ampliar um grupo. Clique no cartão para abrir o grupo; use o X de cada widget para tirá-lo ou **Desagrupar** para desfazer.
- No painel de som, **Saída padrão** escolhe a saída do sistema; **Áudio dos apps** mostra os controles de cada app. Nas plataformas compatíveis, cada app pode usar uma saída própria.
- **Pressione** <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>1</kbd>…<kbd>9</kbd> (<kbd>Control</kbd>+<kbd>Option</kbd>+<kbd>1</kbd>…<kbd>9</kbd> no macOS) para abrir ou focar o app dessa posição.
- **Mude um atalho** em **Configurações** > **Apps**: clique nele e aperte a nova combinação (<kbd>Esc</kbd> cancela). Ela precisa de <kbd>Ctrl</kbd>, <kbd>Alt</kbd> ou <kbd>Super</kbd>/<kbd>Cmd</kbd> com outra tecla; as teclas de função valem sozinhas. Um atalho personalizado acompanha o app quando ele muda de lugar, funciona além da nona posição e toma o lugar do padrão de uma posição que usava a mesma combinação. Abra a linha do app para limpar o atalho ou restaurar o padrão. Se o sistema recusar a combinação, ela aparece como **Inativo**; o macOS e extensões antigas do GNOME não informam isso. No GNOME, atalhos personalizados precisam da extensão mais nova do Pier. O atalho vale pela posição da tecla e é mostrado com o nome do layout americano: em outros layouts, a letra mostrada pode não ser a impressa na tecla.
- **Abra o lançador de qualquer lugar:** em **Configurações** > **Apps**, grave um atalho na linha **Lançador de apps**. Não há padrão, e o lançador não precisa estar na dock. Ele abre no meio do monitor em uso (em alguns sistemas, o monitor da dock); aperte o atalho de novo, <kbd>Esc</kbd> ou clique fora para fechar.
- **Busque além dos apps** no lançador: digite uma conta (`+ - * / ^ %`, parênteses, decimais com ponto ou vírgula) e aperte <kbd>Enter</kbd> para copiar o resultado; encontre as configurações do sistema (todos os módulos das Configurações do Sistema no KDE; Bluetooth, som e rede no GNOME, Cinnamon, Windows e macOS); ou, no Linux e no macOS, comece a linha com um programa do `PATH` para ter **Executar comando**. O comando roda sem terminal, só com <kbd>Enter</kbd> ou clique.
- **Use o lançador no lugar do KRunner** (KDE Plasma): ligue **Usar no lugar do KRunner** abaixo da linha do lançador. O Pier toma os atalhos globais do KRunner (como <kbd>Alt</kbd>+<kbd>Espaço</kbd> e <kbd>Alt</kbd>+<kbd>F2</kbd>) para o lançador e os devolve quando você desliga a opção ou fecha o Pier. A tecla **Search** dedicada e o comando da área de transferência continuam no KRunner. Ele segue instalado e rodando, então digitar na área de trabalho do Plasma ainda o abre. Se o Pier for morto, as teclas voltam na próxima abertura com a opção desligada.

## Particularidades de cada plataforma

### macOS

O Pier pede estas permissões:

- **Acessibilidade** (**Ajustes do Sistema** > **Privacidade e Segurança** > **Acessibilidade**), para listar, focar, minimizar e fechar janelas. Sem ela, o Pier ainda mostra os apps abertos e consegue focá-los, escondê-los e encerrá-los. As configurações do Pier mostram o botão **Conceder permissão** para pedi-la.
- **Automação**, na primeira vez que o Spotify ou o Música tocarem algo, para que o widget de mídia leia e controle esses apps por AppleScript.
- **Gravação de Tela** (macOS 14 ou mais novo), na primeira vez que as prévias das janelas abrirem, para que cada cartão mostre a miniatura da janela. Sem ela, os cartões mostram o ícone do app.
- **Gravação de Áudio do Sistema** (macOS 14.2 ou mais novo), na primeira vez que você mexer no controle de um app no painel de volume. O Pier passa o áudio desse app por ele para mudar o volume. Sem ela, o painel lista os apps mas não muda o volume deles, e mostra um botão que abre o ajuste.
- **Acesso Total ao Disco** (**Ajustes do Sistema** > **Privacidade e Segurança** > **Acesso Total ao Disco**), só para o widget de notificações, que lê o banco do Central de Notificações. Ligue o Pier na lista e abra o app de novo. Dispensar uma notificação no Pier não a tira do Central de Notificações, e o silêncio de um app é feito nos ajustes de notificação dele, que cada linha abre.

Como o app ainda não é assinado com um Apple Developer ID, o macOS pede as permissões de Acessibilidade, de Gravação de Tela e de Gravação de Áudio do Sistema de novo a cada atualização, e o Acesso Total ao Disco precisa ser ligado outra vez.

O macOS tem algumas limitações em relação ao Windows:

- Os apps não podem reservar espaço na tela, então janelas maximizadas passam por baixo da dock. Para evitar isso, ative **Ocultar automaticamente** em **Configurações** > **Aparência**.
- O Dock nativo não pode ser removido. O Pier o deixa em ocultar automaticamente com um atraso muito longo para reaparecer e devolve as suas preferências originais ao sair.
- O widget de mídia só funciona com o Spotify e o Música.
- O widget de Wi-Fi só mostra o nome da rede e as redes por perto se o Pier tiver permissão de Localização. O painel dele pede a permissão.
- O widget de Bluetooth pede a permissão de Bluetooth na primeira vez, não liga nem desliga o Bluetooth (o macOS não permite) e não mostra a bateria dos dispositivos.

### Linux

O Pier oferece suporte ao GNOME 45 a 51, em Wayland e X11, pela extensão do GNOME Shell. A extensão também desenha o material de vidro desfocado atrás da dock e dos painéis, com cantos arredondados, no GNOME. Em compositors Wayland com `zwlr_layer_shell_v1` e `libgtk-layer-shell` instalados (como KDE Plasma 6, Hyprland e compositors wlroots como Sway), o Pier roda nativamente como layer surface: no KDE Plasma 6 ele lista e controla janelas, reserva espaço na tela, oculta em tela cheia, acompanha o cursor e registra atalhos pelo serviço de atalhos globais do KDE (KGlobalAccel); no Hyprland (inclusive no Omarchy) ele faz o mesmo pelo socket do próprio Hyprland, mostra as prévias das janelas quando o `grim` está instalado e, com uma dock em cada monitor, cada uma se oculta por conta própria; em compositors wlroots com `zwlr_foreign_toplevel_manager_v1` ele lista e controla janelas e reserva espaço na tela. Em sessões X11, lista janelas e reserva espaço via EWMH (e aplica o blur do KWin no KDE). Sem layer-shell no Wayland, ele cai para o XWayland. Apps fixados e widgets funcionam em todos.

No KDE Plasma, **Substituir a barra do sistema** põe todos os painéis em **Auto-ocultar** e devolve os modos anteriores quando você desliga a opção ou encerra o Pier (depois de um travamento, na próxima abertura). A opção fica desligada até você escolhê-la, inclusive depois de uma atualização ou de **Redefinir tudo**. O Pier nunca remove um painel. Em Auto-ocultar o painel ainda aparece quando o mouse encosta na borda; para sumir de vez, clique nele com o botão direito, escolha **Mostrar configuração do painel** e depois **Excluir painel**.

Para usar o material de vidro, deixar a dock em outro monitor ou fazer ela seguir o cursor no GNOME, você precisa da versão 6 da extensão. Se **Configurações** > **Geral** oferecer a atualização, clique em **Atualizar a extensão** e depois encerre a sessão e entre de novo.

Rodando como AppImage, o Pier cadastra a própria entrada de menu e os ícones em `~/.local/share` na primeira execução, então a dock aparece no menu de aplicativos sem nenhum ajuste manual.

## Configuração

O Pier guarda as configurações em `config.json`:

- **Windows:** `%APPDATA%\pier\config.json`
- **macOS:** `~/Library/Application Support/pier/config.json`
- **Linux:** `~/.config/pier/config.json`

Se você usava o Pier quando ele se chamava WinDock, o Pier importa as suas configurações, o token do GitHub e o início automático na primeira execução. No GNOME, reinstale a extensão pelas configurações do Pier.

## Solução de problemas

### Lentidão ao passar o mouse

Se a animação ao passar o mouse ficar lenta, experimente **Configurações > Aparência > Reduzir efeitos visuais**. A opção desativa o desfoque e as sombras decorativas da dock e dos ícones, mantendo os widgets e as animações. Ao desativá-la, o material escolhido é restaurado.

### A barra de tarefas ou o Dock não voltou

O Pier restaura a barra de tarefas nativa (ou o Dock do macOS) ao sair. No Windows, um pequeno processo auxiliar também restaura a barra de tarefas quando o Pier é encerrado à força, por exemplo pelo Gerenciador de Tarefas. Se ela continuar sumida (ou no macOS), rode o comando abaixo para restaurá-la:

```sh
%LOCALAPPDATA%\Pier\pier.exe --restore-taskbar                # Windows
/Applications/Pier.app/Contents/MacOS/pier --restore-taskbar   # macOS
```

No GNOME, o Dash volta sozinho. No KDE Plasma, os painéis voltam quando o Pier é encerrado, ou na próxima abertura depois de um travamento; `pier --restore-taskbar` também os devolve.

## Contribuindo

Encontrou um bug ou tem uma ideia? [Abra uma issue](https://github.com/morfhq/pier-dock/issues/new/choose). Para compilar o Pier a partir do código, rodar os testes ou enviar um pull request, veja o [CONTRIBUTING.pt-BR.md](../CONTRIBUTING.pt-BR.md).

## Licença

Copyright © 2026 Nathan Ferreira e Matheus Basilio.

O Pier é software livre: você pode redistribuí-lo e/ou modificá-lo sob os termos da [Licença Pública Geral GNU](../LICENSE), conforme publicada pela Free Software Foundation, na versão 3 da Licença ou (a seu critério) em qualquer versão posterior.

O Pier é distribuído na esperança de que seja útil, mas SEM NENHUMA GARANTIA, nem mesmo a garantia implícita de COMERCIALIZAÇÃO ou de ADEQUAÇÃO A UM DETERMINADO FIM. Consulte a Licença Pública Geral GNU para mais detalhes.
