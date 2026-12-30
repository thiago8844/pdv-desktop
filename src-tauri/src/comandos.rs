//! Comandos expostos à interface. A regra fica nos módulos de negócio.

use std::sync::Arc;

use tauri::{State, async_runtime::Mutex};

use crate::caixa::{self, Abertura, CaixaAberto, Fechamento, Movimento, ResumoDoCaixa};
use crate::catalogo::{self, Situacao};
use crate::api::{ClienteBuscado, ConfiguracaoNfce, ResultadoDaConsulta, ResultadoDaTransmissao, SituacaoDaContingencia};
use crate::atualizacao;
use crate::impressora::{self, ConfiguracaoImpressora, Linha};
use crate::pdf;
use std::path::PathBuf;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;
use crate::nfce::{self, DadosDaConfiguracaoNfce, NotaLocal};
use crate::cancelamento::{self, VendaDoCaixa};
use crate::vendas::{self, DetalhesDaVenda};
use crate::cliente::{self, CadastroDeCliente, ClienteNovo};
use crate::venda::{self, Alcada, EntradaDeVenda, Forma, ItemDeEntrada, Previa, Produto, TotaisDosItens, VendaRegistrada, Vendedor};
use crate::fila::{self, Resumo};

use crate::{
    api::{OpcoesPdv, Operador},
    ativacao::{self, Dispositivo, EstadoDoTerminal, TokenGuardado},
    banco::Banco,
    cofre::CofreDoSistema,
    configuracao::{self, ConfiguracaoPdv},
    erro::{Erro, Resultado},
    sessao::{self, OperadorLogado, SessaoAberta},
};

#[derive(Default)]
pub struct Memoria {
    token: TokenGuardado,
    sessao: Option<SessaoAberta>,
}

pub struct Aplicacao {
    pub banco: Arc<Banco>,
    /// Uma chamada à API por vez: o código de ativação é de uso único e o instante assinado só pode crescer.
    pub memoria: Arc<Mutex<Memoria>>,
    /// Pasta de dados do aplicativo (banco e DANFE baixados).
    pub pasta: std::path::PathBuf,
}

#[tauri::command]
pub fn estado_do_terminal(app: State<'_, Aplicacao>) -> Resultado<Option<EstadoDoTerminal>> {
    ativacao::estado(&app.banco)
}

#[tauri::command]
pub async fn ativar_terminal(app: State<'_, Aplicacao>, chave: String) -> Resultado<()> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();
    let nome = gethostname::gethostname().to_string_lossy().into_owned();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        ativacao::ativar(
            &banco,
            &CofreDoSistema,
            &chave,
            &nome,
            cfg!(debug_assertions),
        )
        .await?;
        // O que estava na memória era do vínculo anterior.
        *memoria = Memoria::default();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn atualizar_terminal(app: State<'_, Aplicacao>) -> Resultado<()> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        ativacao::atualizar(
            &banco,
            &mut Dispositivo {
                cofre: &CofreDoSistema,
                token: &mut memoria.token,
            },
        )
        .await
    })
    .await
}

#[tauri::command]
pub async fn desvincular_terminal(app: State<'_, Aplicacao>) -> Resultado<()> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        ativacao::desvincular(
            &banco,
            &mut Dispositivo {
                cofre: &CofreDoSistema,
                token: &mut memoria.token,
            },
        )
        .await?;
        *memoria = Memoria::default();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn listar_operadores(app: State<'_, Aplicacao>) -> Resultado<Vec<Operador>> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        sessao::operadores(
            &banco,
            &mut Dispositivo {
                cofre: &CofreDoSistema,
                token: &mut memoria.token,
            },
        )
        .await
    })
    .await
}

#[tauri::command]
pub async fn entrar(
    app: State<'_, Aplicacao>,
    email: String,
    senha: String,
) -> Resultado<OperadorLogado> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let mut dispositivo = Dispositivo {
            cofre: &CofreDoSistema,
            token: &mut memoria.token,
        };
        let aberta = sessao::entrar(&banco, &mut dispositivo, &email, &senha).await?;
        let operador = aberta.operador.clone();
        memoria.sessao = Some(aberta);
        Ok(operador)
    })
    .await
}

#[tauri::command]
pub async fn operador_logado(app: State<'_, Aplicacao>) -> Resultado<Option<OperadorLogado>> {
    Ok(app
        .memoria
        .lock()
        .await
        .sessao
        .as_ref()
        .map(|s| s.operador.clone()))
}

#[tauri::command]
pub async fn sair(app: State<'_, Aplicacao>) -> Resultado<()> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        if let Some(aberta) = memoria.sessao.take() {
            let mut dispositivo = Dispositivo {
                cofre: &CofreDoSistema,
                token: &mut memoria.token,
            };
            // A saída local não depende da rede.
            let _ = sessao::sair(&banco, &mut dispositivo, &aberta).await;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn ler_configuracao_pdv(app: State<'_, Aplicacao>) -> Resultado<ConfiguracaoPdv> {
    let banco = app.banco.clone();
    let memoria = app.memoria.lock().await;
    sessao::exigir_gerente(memoria.sessao.as_ref())?;
    configuracao::ler(&banco)
}

#[tauri::command]
pub async fn salvar_configuracao_pdv(
    app: State<'_, Aplicacao>,
    configuracao: ConfiguracaoPdv,
) -> Resultado<()> {
    let banco = app.banco.clone();
    let memoria = app.memoria.lock().await;
    sessao::exigir_gerente(memoria.sessao.as_ref())?;
    configuracao::salvar(&banco, &configuracao)
}

#[tauri::command]
pub async fn buscar_opcoes_pdv(app: State<'_, Aplicacao>) -> Resultado<OpcoesPdv> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_gerente(sessao.as_ref())?;
        sessao::opcoes(
            &banco,
            &mut Dispositivo {
                cofre: &CofreDoSistema,
                token,
            },
            aberta,
        )
        .await
    })
    .await
}

/// Configuração da NFC-e no servidor (série, próximo número, CSC, ambiente, certificado). Só o gerente.
#[tauri::command]
pub async fn ler_configuracao_nfce(app: State<'_, Aplicacao>) -> Resultado<ConfiguracaoNfce> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_gerente(sessao.as_ref())?;
        nfce::ler_configuracao(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }, aberta).await
    })
    .await
}

#[tauri::command]
pub async fn salvar_configuracao_nfce(
    app: State<'_, Aplicacao>,
    dados: DadosDaConfiguracaoNfce,
) -> Resultado<ConfiguracaoNfce> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_gerente(sessao.as_ref())?;
        nfce::salvar_configuracao(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }, aberta, &dados).await
    })
    .await
}

/// Pede ao servidor a NFC-e da venda (`venda` é o id da operação que registrou a venda). A recusa do emissor volta
/// como nota `rejeitada`, com o motivo; falha de rede ou bloqueio do servidor volta como erro e a nota fica para repetir.
#[tauri::command]
pub async fn emitir_nfce(
    app: State<'_, Aplicacao>,
    venda: String,
    cpf: Option<String>,
    email: Option<String>,
    motivo_da_contingencia: Option<String>,
) -> Resultado<NotaLocal> {
    let pasta = app.pasta.clone();
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        let mut dispositivo = Dispositivo { cofre: &CofreDoSistema, token };
        let nota = nfce::emitir(&banco, &mut dispositivo, aberta, &venda, cpf.as_deref(), email.as_deref(), motivo_da_contingencia.as_deref()).await?;
        // O DANFE e o XML ficam no computador desde já: reimprimir e conferir não dependem da internet.
        nfce::guardar_arquivos(&banco, &mut dispositivo, aberta, &pasta, &venda).await;
        Ok(nota)
    })
    .await
}

/// Notas deste computador que não chegaram a bom termo (só lê o banco local, não depende da internet).
#[tauri::command]
pub fn pendencias_fiscais(app: State<'_, Aplicacao>) -> Resultado<Vec<nfce::Pendencia>> {
    nfce::pendencias(&app.banco)
}

/// Tenta de novo, em fila, as NFC-e que não saíram. Guarda DANFE e XML das que saíram.
#[tauri::command]
pub async fn reenviar_nfce_pendentes(app: State<'_, Aplicacao>) -> Resultado<nfce::ResultadoDoReenvio> {
    let pasta = app.pasta.clone();
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        let mut dispositivo = Dispositivo { cofre: &CofreDoSistema, token };
        let (resultado, emitidas) = nfce::reenviar_pendentes(&banco, &mut dispositivo, aberta).await?;
        for venda in emitidas {
            nfce::guardar_arquivos(&banco, &mut dispositivo, aberta, &pasta, &venda).await;
        }
        Ok(resultado)
    })
    .await
}

/// Baixa o DANFE da nota (se ainda não estiver no computador) e o abre no leitor de PDF do sistema, de onde o
/// operador imprime na impressora que quiser. Devolve o caminho do arquivo.
#[tauri::command]
pub async fn imprimir_danfe(app: State<'_, Aplicacao>, venda: String) -> Resultado<String> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();
    let pasta = app.pasta.clone();

    em_segundo_plano(async move {
        let caminho = {
            let mut memoria = memoria.lock().await;
            let Memoria { token, sessao } = &mut *memoria;
            let aberta = sessao::exigir_logado(sessao.as_ref())?;
            nfce::danfe_em_disco(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }, aberta, &pasta, &venda).await?
        };
        open::that_detached(&caminho).map_err(|e| {
            Erro::novo(
                "sem_leitor_de_pdf",
                format!("O DANFE foi baixado, mas nenhum programa abriu o PDF ({e}). Ele está em {}.", caminho.display()),
            )
        })?;
        Ok(caminho.display().to_string())
    })
    .await
}

/// Abre o "salvar como" do sistema, já em Documentos e com o nome sugerido. `None` se o operador desistir.
/// Roda fora da thread da interface, que é quem desenha o diálogo.
async fn escolher_destino(janela: tauri::AppHandle, nome: String) -> Resultado<Option<PathBuf>> {
    let escolhido = tauri::async_runtime::spawn_blocking(move || {
        let mut dialogo = janela.dialog().file().add_filter("PDF", &["pdf"]).set_file_name(nome.replace(['/', '\\'], "-"));
        if let Ok(documentos) = janela.path().document_dir() {
            dialogo = dialogo.set_directory(documentos);
        }
        dialogo.blocking_save_file()
    })
    .await
    .map_err(|e| Erro::novo("disco", format!("Não foi possível abrir a escolha do arquivo: {e}")))?;
    escolhido
        .map(|arquivo| arquivo.into_path().map_err(|e| Erro::novo("disco", format!("Escolha uma pasta do computador: {e}"))))
        .transpose()
}

fn nao_gravou(erro: std::io::Error) -> Erro {
    Erro::novo("disco", format!("Não foi possível salvar o PDF: {erro}"))
}

/// Salva o comprovante (ou a promissória) em PDF onde o operador escolher. Devolve o caminho, ou `None` se desistiu.
#[tauri::command]
pub async fn salvar_pdf(janela: tauri::AppHandle, nome: String, linhas: Vec<Linha>, colunas: usize) -> Resultado<Option<String>> {
    let Some(destino) = escolher_destino(janela, nome).await? else { return Ok(None) };
    std::fs::write(&destino, pdf::gerar(&linhas, colunas)).map_err(nao_gravou)?;
    Ok(Some(destino.display().to_string()))
}

/// Salva uma cópia do DANFE da NFC-e como `NFC{chave}.pdf`, onde o operador escolher.
#[tauri::command]
pub async fn salvar_danfe(janela: tauri::AppHandle, app: State<'_, Aplicacao>, venda: String) -> Resultado<Option<String>> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();
    let pasta = app.pasta.clone();

    let (origem, nome) = em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        let origem = nfce::danfe_em_disco(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }, aberta, &pasta, &venda).await?;
        let chave = nfce::da_venda(&banco, &venda)?.and_then(|nota| nota.chave).unwrap_or_default();
        Ok((origem, format!("NFC{chave}.pdf")))
    })
    .await?;

    let Some(destino) = escolher_destino(janela, nome).await? else { return Ok(None) };
    std::fs::copy(&origem, &destino).map_err(nao_gravou)?;
    Ok(Some(destino.display().to_string()))
}

/// Notas da empresa em contingência (faixa de aviso e central). Só com conexão.
#[tauri::command]
pub async fn situacao_da_contingencia(app: State<'_, Aplicacao>) -> Resultado<SituacaoDaContingencia> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        nfce::situacao_da_contingencia(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }, aberta).await
    })
    .await
}

#[tauri::command]
pub async fn transmitir_contingencia(app: State<'_, Aplicacao>) -> Resultado<ResultadoDaTransmissao> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        nfce::transmitir_contingencia(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }, aberta).await
    })
    .await
}

#[tauri::command]
pub async fn consultar_contingencia(app: State<'_, Aplicacao>, id: i64) -> Resultado<ResultadoDaConsulta> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        nfce::consultar_da_contingencia(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }, aberta, id).await
    })
    .await
}

#[tauri::command]
pub async fn nota_da_venda(app: State<'_, Aplicacao>, venda: String) -> Resultado<Option<NotaLocal>> {
    let memoria = app.memoria.lock().await;
    sessao::exigir_logado(memoria.sessao.as_ref())?;
    nfce::da_venda(&app.banco, &venda)
}

#[tauri::command]
pub async fn consultar_nfce(app: State<'_, Aplicacao>, venda: String) -> Resultado<NotaLocal> {
    let pasta = app.pasta.clone();
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        let mut dispositivo = Dispositivo { cofre: &CofreDoSistema, token };
        let nota = nfce::consultar(&banco, &mut dispositivo, aberta, &venda).await?;
        nfce::guardar_arquivos(&banco, &mut dispositivo, aberta, &pasta, &venda).await;
        Ok(nota)
    })
    .await
}

/// Produtos com cadastro fiscal incompleto (aviso antes da venda). Nunca falha: sem rede, vale a última lista.
#[tauri::command]
pub async fn produtos_fiscais_incompletos(app: State<'_, Aplicacao>) -> Resultado<Vec<crate::api::ProdutoIncompleto>> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        nfce::produtos_incompletos(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }, aberta).await
    })
    .await
}

#[tauri::command]
pub async fn cancelar_nfce(app: State<'_, Aplicacao>, venda: String, justificativa: String) -> Resultado<NotaLocal> {
    let pasta = app.pasta.clone();
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        let mut dispositivo = Dispositivo { cofre: &CofreDoSistema, token };
        let nota = nfce::cancelar(&banco, &mut dispositivo, aberta, &venda, &justificativa).await?;
        nfce::guardar_arquivos(&banco, &mut dispositivo, aberta, &pasta, &venda).await;
        Ok(nota)
    })
    .await
}

/// O caixa é um por computador: quem entra depois encontra o mesmo caixa aberto.
#[tauri::command]
pub async fn estado_do_caixa(app: State<'_, Aplicacao>) -> Resultado<Option<CaixaAberto>> {
    let memoria = app.memoria.lock().await;
    sessao::exigir_logado(memoria.sessao.as_ref())?;
    caixa::atual(&app.banco)
}

#[tauri::command]
pub async fn opcoes_de_abertura(app: State<'_, Aplicacao>) -> Resultado<Abertura> {
    let memoria = app.memoria.lock().await;
    sessao::exigir_logado(memoria.sessao.as_ref())?;
    caixa::opcoes_de_abertura(&app.banco)
}

#[tauri::command]
pub async fn abrir_caixa(
    app: State<'_, Aplicacao>,
    valor: String,
    turno: Option<String>,
) -> Resultado<CaixaAberto> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let operador = sessao::exigir_logado(memoria.sessao.as_ref())?
            .operador
            .operador
            .clone();
        caixa::abrir(&banco, &operador, &valor, turno.as_deref())?;
        let Memoria { token, .. } = &mut *memoria;
        // Tenta enviar já. Sem conexão, a abertura fica na fila e segue no próximo envio.
        let _ = fila::enviar(
            &banco,
            &mut Dispositivo {
                cofre: &CofreDoSistema,
                token,
            },
        )
        .await;
        caixa::atual(&banco)?.ok_or_else(|| Erro::novo("caixa_perdido", "O caixa não foi gravado."))
    })
    .await
}

#[tauri::command]
pub async fn sincronizar_fila(app: State<'_, Aplicacao>) -> Resultado<Resumo> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, .. } = &mut *memoria;
        fila::enviar(
            &banco,
            &mut Dispositivo {
                cofre: &CofreDoSistema,
                token,
            },
        )
        .await
    })
    .await
}

#[tauri::command]
pub fn estado_da_fila(app: State<'_, Aplicacao>) -> Resultado<Resumo> {
    fila::resumo(&app.banco)
}

#[tauri::command]
pub async fn sincronizar_catalogo(app: State<'_, Aplicacao>) -> Resultado<Situacao> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, .. } = &mut *memoria;
        let mut dispositivo = Dispositivo { cofre: &CofreDoSistema, token };
        let situacao = catalogo::sincronizar(&banco, &mut dispositivo).await?;
        // O saldo é só informativo: sem ele a venda segue, com o que já estava gravado.
        let _ = catalogo::sincronizar_saldos(&banco, &mut dispositivo).await;
        Ok(situacao)
    })
    .await
}

#[tauri::command]
pub fn estado_do_catalogo(app: State<'_, Aplicacao>) -> Resultado<Situacao> {
    catalogo::situacao(&app.banco)
}

#[tauri::command]
pub async fn buscar_produtos(app: State<'_, Aplicacao>, termo: String) -> Resultado<Vec<Produto>> {
    let memoria = app.memoria.lock().await;
    sessao::exigir_logado(memoria.sessao.as_ref())?;
    venda::buscar(&app.banco, &termo)
}

/// Vendas do caixa aberto e o que o operador pode cancelar.
#[tauri::command]
pub async fn vendas_do_caixa(app: State<'_, Aplicacao>) -> Resultado<Vec<VendaDoCaixa>> {
    let memoria = app.memoria.lock().await;
    let aberta = sessao::exigir_logado(memoria.sessao.as_ref())?;
    let permissoes = &aberta.operador.permissoes;
    cancelamento::listar(&app.banco, &aberta.operador.operador, permissoes.administrador, permissoes.cancelar_venda)
}

/// Itens, pagamentos e parcelas de uma venda deste computador.
#[tauri::command]
pub async fn detalhes_da_venda(app: State<'_, Aplicacao>, venda: String) -> Resultado<DetalhesDaVenda> {
    let memoria = app.memoria.lock().await;
    sessao::exigir_logado(memoria.sessao.as_ref())?;
    vendas::detalhes(&app.banco, &venda)
}

/// Traz do servidor o que mudou nas vendas: NFC-e e cancelamentos feitos pelo sistema web.
#[tauri::command]
pub async fn sincronizar_vendas(app: State<'_, Aplicacao>, vendas: Vec<String>) -> Resultado<()> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        vendas::sincronizar(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }, aberta, &vendas).await
    })
    .await
}

/// Grava o cancelamento de uma venda do caixa aberto e tenta enviá-lo já.
#[tauri::command]
pub async fn cancelar_venda(
    app: State<'_, Aplicacao>,
    venda: String,
    motivo: String,
    // Quando a venda tem NFC-e autorizada, o motivo também vira a justificativa do cancelamento da nota.
    cancelar_nota: Option<bool>,
) -> Resultado<()> {
    let pasta = app.pasta.clone();
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        let permissoes = &aberta.operador.permissoes;
        let (administrador, pode_cancelar) = (permissoes.administrador, permissoes.cancelar_venda);
        let operador = aberta.operador.operador.clone();
        let mut dispositivo = Dispositivo { cofre: &CofreDoSistema, token };

        cancelamento::cancelar_com_nota(
            &banco, &mut dispositivo, aberta, &pasta, &operador, administrador, pode_cancelar, &venda, &motivo, cancelar_nota == Some(true),
        )
        .await?;
        let _ = fila::enviar(&banco, &mut dispositivo).await;
        Ok(())
    })
    .await
}

/// Busca clientes no servidor. Sem conexão, o erro orienta a cadastrar o cliente.
#[tauri::command]
pub async fn buscar_clientes(app: State<'_, Aplicacao>, termo: String) -> Resultado<Vec<ClienteBuscado>> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let Memoria { token, sessao } = &mut *memoria;
        let aberta = sessao::exigir_logado(sessao.as_ref())?;
        cliente::buscar(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }, aberta, &termo).await
    })
    .await
}

/// Cadastra o cliente na fila (funciona sem conexão) e devolve a operação que a venda vai citar.
#[tauri::command]
pub async fn cadastrar_cliente(app: State<'_, Aplicacao>, nome: String, documento: String) -> Resultado<ClienteNovo> {
    let memoria = app.memoria.lock().await;
    let operador = &sessao::exigir_logado(memoria.sessao.as_ref())?.operador.operador;
    cliente::cadastrar(&app.banco, operador, &nome, &documento)
}

/// Cadastros de cliente feitos neste computador, com a situação de cada envio.
#[tauri::command]
pub async fn cadastros_de_clientes(app: State<'_, Aplicacao>) -> Resultado<Vec<CadastroDeCliente>> {
    let memoria = app.memoria.lock().await;
    sessao::exigir_logado(memoria.sessao.as_ref())?;
    cliente::cadastros(&app.banco)
}

/// Formas de pagamento e condições que o balcão pode usar, do catálogo local.
#[tauri::command]
pub async fn formas_de_pagamento(app: State<'_, Aplicacao>) -> Resultado<Vec<Forma>> {
    let memoria = app.memoria.lock().await;
    sessao::exigir_logado(memoria.sessao.as_ref())?;
    venda::formas(&app.banco)
}

/// Vendedores do catálogo local.
#[tauri::command]
pub async fn vendedores_do_catalogo(app: State<'_, Aplicacao>) -> Resultado<Vec<Vendedor>> {
    let memoria = app.memoria.lock().await;
    sessao::exigir_logado(memoria.sessao.as_ref())?;
    venda::vendedores(&app.banco)
}

fn alcada_de(aberta: &SessaoAberta) -> Alcada {
    Alcada {
        aplicar_desconto: aberta.operador.permissoes.aplicar_desconto,
        desconto_maximo: aberta.operador.desconto_maximo_percentual.clone(),
    }
}

/// Bruto, descontos e líquido dos itens, para a tela saber quanto as formas de pagamento precisam cobrir.
#[tauri::command]
pub async fn totais_da_venda(
    app: State<'_, Aplicacao>,
    itens: Vec<ItemDeEntrada>,
    desconto: Option<String>,
) -> Resultado<TotaisDosItens> {
    let memoria = app.memoria.lock().await;
    let alcada = alcada_de(sessao::exigir_logado(memoria.sessao.as_ref())?);
    venda::totais_dos_itens(&app.banco, &alcada, &itens, desconto.as_deref())
}

/// Total com acréscimos, o que falta cobrir e a parte em dinheiro, enquanto o operador escolhe as formas.
#[tauri::command]
pub async fn previa_da_venda(app: State<'_, Aplicacao>, entrada: EntradaDeVenda) -> Resultado<Previa> {
    let memoria = app.memoria.lock().await;
    let alcada = alcada_de(sessao::exigir_logado(memoria.sessao.as_ref())?);
    venda::previa(&app.banco, &alcada, &entrada)
}

/// Grava a venda na fila e tenta enviá-la já. Sem conexão, ela segue no próximo envio.
#[tauri::command]
pub async fn registrar_venda(app: State<'_, Aplicacao>, entrada: EntradaDeVenda) -> Resultado<VendaRegistrada> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let operador = sessao::exigir_logado(memoria.sessao.as_ref())?.operador.operador.clone();
        let alcada = alcada_de(sessao::exigir_logado(memoria.sessao.as_ref())?);
        let registrada = venda::registrar(&banco, &operador, &alcada, &entrada)?;
        let Memoria { token, .. } = &mut *memoria;
        let _ = fila::enviar(
            &banco,
            &mut Dispositivo {
                cofre: &CofreDoSistema,
                token,
            },
        )
        .await;
        Ok(registrada)
    })
    .await
}

#[tauri::command]
pub async fn resumo_do_caixa(app: State<'_, Aplicacao>) -> Resultado<Option<ResumoDoCaixa>> {
    let memoria = app.memoria.lock().await;
    sessao::exigir_logado(memoria.sessao.as_ref())?;
    caixa::resumo(&app.banco)
}

#[tauri::command]
pub async fn movimentar_caixa(
    app: State<'_, Aplicacao>,
    movimento: Movimento,
    valor: String,
    motivo: Option<String>,
) -> Resultado<()> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let aberta = sessao::exigir_logado(memoria.sessao.as_ref())?;
        let (operador, administrador) = (aberta.operador.operador.clone(), aberta.operador.permissoes.administrador);
        caixa::movimentar(&banco, &operador, administrador, movimento, &valor, motivo.as_deref())?;
        let Memoria { token, .. } = &mut *memoria;
        let _ = fila::enviar(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }).await;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn fechar_caixa(
    app: State<'_, Aplicacao>,
    valor_contado: String,
    motivo: Option<String>,
) -> Resultado<Fechamento> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();

    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        let aberta = sessao::exigir_logado(memoria.sessao.as_ref())?;
        let (operador, administrador) = (aberta.operador.operador.clone(), aberta.operador.permissoes.administrador);
        let fechamento = caixa::fechar(&banco, &operador, administrador, &valor_contado, motivo.as_deref())?;
        let Memoria { token, .. } = &mut *memoria;
        let _ = fila::enviar(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token }).await;
        Ok(fechamento)
    })
    .await
}

/// O cofre do sistema bloqueia a thread, então a tarefa roda fora das threads do executor.
async fn em_segundo_plano<T, F>(tarefa: F) -> Resultado<T>
where
    T: Send + 'static,
    F: std::future::Future<Output = Resultado<T>> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || tauri::async_runtime::block_on(tarefa))
        .await
        .map_err(|e| Erro::novo("falha_interna", format!("A operação foi interrompida: {e}")))?
}

// --- Impressora térmica e gaveta

/// Configuração da impressora deste computador, para a venda decidir como imprimir. Qualquer operador logado lê.
#[tauri::command]
pub async fn ler_configuracao_impressora(app: State<'_, Aplicacao>) -> Resultado<ConfiguracaoImpressora> {
    let memoria = app.memoria.lock().await;
    sessao::exigir_logado(memoria.sessao.as_ref())?;
    impressora::ler(&app.banco)
}

/// Grava a impressora. `senha`: ausente mantém a atual; vazia apaga; texto substitui (fica no cofre do sistema).
#[tauri::command]
pub async fn salvar_configuracao_impressora(
    app: State<'_, Aplicacao>,
    configuracao: ConfiguracaoImpressora,
    senha: Option<String>,
) -> Resultado<()> {
    let memoria = app.memoria.lock().await;
    sessao::exigir_gerente(memoria.sessao.as_ref())?;
    impressora::salvar(&app.banco, &configuracao, senha.as_deref())
}

/// Envia as linhas à impressora térmica. O envio é bloqueante (rede, programa externo): roda fora da thread da interface.
async fn enviar_a_impressora(banco: std::sync::Arc<crate::banco::Banco>, montar: impl FnOnce(&ConfiguracaoImpressora) -> Vec<u8> + Send + 'static) -> Resultado<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let configuracao = impressora::ler(&banco)?;
        if !configuracao.configurada() {
            return Err(Erro::novo(
                "impressora_nao_configurada",
                "Nenhuma impressora configurada. O gerente configura em Configurações > Impressora térmica.",
            ));
        }
        impressora::enviar(&configuracao, &montar(&configuracao))
    })
    .await
    .map_err(|e| Erro::novo("falha_interna", format!("A impressão foi interrompida: {e}")))?
}

#[tauri::command]
pub async fn imprimir_termico(app: State<'_, Aplicacao>, linhas: Vec<Linha>) -> Resultado<()> {
    {
        let memoria = app.memoria.lock().await;
        sessao::exigir_logado(memoria.sessao.as_ref())?;
    }
    enviar_a_impressora(app.banco.clone(), move |configuracao| impressora::montar(&linhas, configuracao)).await
}

#[tauri::command]
pub async fn abrir_gaveta(app: State<'_, Aplicacao>) -> Resultado<()> {
    {
        let memoria = app.memoria.lock().await;
        sessao::exigir_logado(memoria.sessao.as_ref())?;
    }
    enviar_a_impressora(app.banco.clone(), |configuracao| impressora::montar_gaveta(configuracao)).await
}

/// Página de teste na impressora salva (acentos, largura, corte). Só o gerente.
#[tauri::command]
pub async fn testar_impressora(app: State<'_, Aplicacao>) -> Resultado<()> {
    {
        let memoria = app.memoria.lock().await;
        sessao::exigir_gerente(memoria.sessao.as_ref())?;
    }
    enviar_a_impressora(app.banco.clone(), |configuracao| impressora::montar(&impressora::pagina_de_teste(configuracao), configuracao)).await
}

/// Impressoras que o sistema já conhece, para o gerente escolher o nome certo. Só o gerente.
#[tauri::command]
pub async fn impressoras_do_sistema(app: State<'_, Aplicacao>) -> Resultado<Vec<impressora::ImpressoraDoSistema>> {
    {
        let memoria = app.memoria.lock().await;
        sessao::exigir_gerente(memoria.sessao.as_ref())?;
    }
    tauri::async_runtime::spawn_blocking(impressora::impressoras_do_sistema)
        .await
        .map_err(|e| Erro::novo("falha_interna", format!("A consulta foi interrompida: {e}")))
}

// --- Atualização automática

/// Versão deste aplicativo, para a tela mostrar e o servidor comparar.
#[tauri::command]
pub fn versao_do_aplicativo(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Pergunta ao painel central se há versão mais nova. Sem conexão devolve erro `sem_conexao` (a tela ignora em silêncio).
#[tauri::command]
pub async fn verificar_atualizacao(app: tauri::AppHandle, estado: State<'_, Aplicacao>) -> Resultado<Option<atualizacao::Oferta>> {
    let base = atualizacao::url_do_painel(&estado.banco)?;
    atualizacao::verificar(&base, &app.package_info().version.to_string()).await
}

/// Baixa, confere e instala a versão mais nova. Consulta de novo o servidor em vez de aceitar uma oferta vinda da tela.
/// Se o instalador assumir, o aplicativo fecha (o instalador reabre).
#[tauri::command]
pub async fn instalar_atualizacao(app: tauri::AppHandle, estado: State<'_, Aplicacao>) -> Resultado<atualizacao::Instalacao> {
    let base = atualizacao::url_do_painel(&estado.banco)?;
    let versao = app.package_info().version.to_string();
    let oferta = atualizacao::verificar(&base, &versao)
        .await?
        .ok_or_else(|| Erro::novo("sem_atualizacao", "Não há versão nova para instalar."))?;
    let pasta = estado.pasta.join("atualizacoes");
    let arquivo = atualizacao::baixar(&base, &oferta, &pasta).await?;
    let instalacao = tauri::async_runtime::spawn_blocking(move || atualizacao::instalar(&arquivo))
        .await
        .map_err(|e| Erro::novo("falha_interna", format!("A instalação foi interrompida: {e}")))??;
    if instalacao == atualizacao::Instalacao::Reiniciando {
        app.exit(0);
    }
    Ok(instalacao)
}

// --- Cliente bloqueado

/// O que está guardado sobre o bloqueio, sem rede: a tela decide com isso.
#[tauri::command]
pub fn situacao_do_bloqueio(app: State<'_, Aplicacao>) -> Resultado<Option<ativacao::Bloqueio>> {
    ativacao::bloqueio(&app.banco)
}

/// Confere com o servidor se a empresa continua bloqueada (ou foi liberada) e devolve a situação.
#[tauri::command]
pub async fn verificar_bloqueio(app: State<'_, Aplicacao>) -> Resultado<Option<ativacao::Bloqueio>> {
    let banco = app.banco.clone();
    let memoria = app.memoria.clone();
    em_segundo_plano(async move {
        let mut memoria = memoria.lock().await;
        ativacao::verificar_bloqueio(&banco, &mut Dispositivo { cofre: &CofreDoSistema, token: &mut memoria.token }).await
    })
    .await
}
