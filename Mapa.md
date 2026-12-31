# Main.rs
. main.rs (o loop principal e que puxa os modulos)
# Interface :
. ui.rs (Renderizador da tela) {
    . draw.rs (a função `draw`)
    . config.rs (`UiTheme`, keys do Config.ini e formato padrão)
    . colors.rs (aplicação das cores)
    . tags.rs (`{$Intens}` e tags das linhas)
    . system.rs (`{OS}`, `{PType}` e tags de sistema)
    . cava.rs (`{$cava=N}`)
    . bar.rs (TopBar e BottomBar, com suas tags)
    . layout.rs (`<L> <C> <R>` e montagem das linhas)
    . list.rs (lista de arquivos e barra de porcentagem)
    . menu.rs (menus)
    . output.rs (saída de comandos)
    . datetime.rs (datas dos arquivos)
}
. menu (Gerencia Menus)
# Acoes
. app.rs (Gerencia as Acoes e Input) {
    . command.rs (Gerencia funcoes dos comandos)
    . file_ops.rs (Operações de arquivo: apagar e colar)
    . jobs.rs (Tarefas demoradas em segundo plano)
    . listing.rs (Leitura da pasta atual e tamanhos)
    . mark.rs (Marcações: *, C, X e D)
    . navigation.rs (Cursor, abrir itens e ir para uma pasta)
    . types.rs (Tipos usados pelo App)
}
. key.rs (Input do usurario)
. archive.rs (Empacotar / descompactar: .zip e .tar.gz (também lê .tgz))
. fsops.rs (Operações no sistema de arquivos: copiar, mover, apagar, renomear, criar)
. shell.rs (Roda um comando em segundo plano e guarda a saída para mostrar na janelinha)
. term.rs (Terminal: entrar/sair do modo "tela cheia" e rodar programas externos)
. update.rs (Update : Cuida da instalcao e atualizacao)
# Configuracoes
. config.rs (o gerenciador do principal Config.ini)
. lang.rs (o modulo que gerenciar a Traducao)
# mods de ajuda
. util.rs (Funções pequenas de apoio (formatação, caminhos). Não dependem de nenhum outro módulo)
. safe.rs (Isolamento de falhas: cada funcionalidade roda dentro de `run`)
. editor.rs (Editor/visualizador de texto nativo (ReadOnly ou Write+Read))
. open.rs (Abrir / executar arquivos fora do explorador (programa padrão, nano, executáveis))
. size.rs (Cálculo do tamanho das pastas em segundo plano)