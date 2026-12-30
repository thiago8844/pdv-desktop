//! NFC-e. A nota é emitida pelo servidor (IntegraNotas): o terminal pede, mostra o resultado e deixa o gerente
//! conferir e acertar a configuração (série, próximo número, CSC). Certificado, token e ambiente só mudam no sistema web.

use std::path::{Path, PathBuf};

use chrono::Local;
use rusqlite::{OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    api::{Api, ConfiguracaoNfce, ProdutoIncompleto, ProdutosIncompletos, NotaEmitida, RecusaDaNfce, ResultadoDaConsulta, ResultadoDaTransmissao, SituacaoDaContingencia, SituacaoDaNota},
    ativacao::{self, Dispositivo},
    banco::Banco,
    cliente,
    configuracao::{self, PoliticaNfce},
    fila,
    erro::{Erro, Resultado},
    sessao::SessaoAberta,
};

/// Andamento da NFC-e de uma venda neste computador.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Situacao {
    /// Ainda não saiu: sem conexão, venda sem subir ou o servidor pediu para tentar de novo.
    Pendente,
    /// A chamada está em andamento (ou o aplicativo fechou no meio dela: repetir é seguro).
    Emitindo,
    Autorizada,
    /// Emitida com a SEFAZ fora do ar: o servidor transmite depois (etapa 4).
    Contingencia,
    Rejeitada,
    /// O servidor não sabe se a nota saiu: só o gerente resolve, conferindo no emissor.
    Incerta,
    Cancelada,
}

impl Situacao {
    fn texto(self) -> &'static str {
        match self {
            Self::Pendente => "pendente",
            Self::Emitindo => "emitindo",
            Self::Autorizada => "autorizada",
            Self::Contingencia => "contingencia",
            Self::Rejeitada => "rejeitada",
            Self::Incerta => "incerta",
            Self::Cancelada => "cancelada",
        }
    }

    fn de(texto: &str) -> Self {
        match texto {
            "emitindo" => Self::Emitindo,
            "autorizada" => Self::Autorizada,
            "contingencia" => Self::Contingencia,
            "rejeitada" => Self::Rejeitada,
            "incerta" => Self::Incerta,
            "cancelada" => Self::Cancelada,
            _ => Self::Pendente,
        }
    }

    /// Há uma nota (válida ou cancelada) no servidor.
    fn tem_nota(self) -> bool {
        matches!(self, Self::Autorizada | Self::Contingencia | Self::Cancelada)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NotaLocal {
    /// Id da operação `venda.registrar`.
    pub venda: String,
    pub situacao: Situacao,
    pub nfce_id: Option<i64>,
    pub numero: Option<i64>,
    pub serie: Option<i64>,
    pub chave: Option<String>,
    pub imprimivel: bool,
    pub codigo: Option<String>,
    /// Orientação para o operador (motivo da recusa, o que fazer em seguida).
    pub mensagem: Option<String>,
    /// Detalhes técnicos da recusa, um por linha.
    pub erros: Vec<String>,
    pub cpf: Option<String>,
    pub email: Option<String>,
    pub tentativas: i64,
    pub atualizado_em: String,
}

impl NotaLocal {
    fn nova(venda: &str) -> Self {
        Self {
            venda: venda.to_string(),
            situacao: Situacao::Pendente,
            nfce_id: None,
            numero: None,
            serie: None,
            chave: None,
            imprimivel: false,
            codigo: None,
            mensagem: None,
            erros: Vec::new(),
            cpf: None,
            email: None,
            tentativas: 0,
            atualizado_em: String::new(),
        }
    }

    fn da_linha(linha: &Row<'_>) -> rusqlite::Result<Self> {
        let erros: String = linha.get("erros")?;
        Ok(Self {
            venda: linha.get("venda")?,
            situacao: Situacao::de(&linha.get::<_, String>("situacao")?),
            nfce_id: linha.get("nfce_id")?,
            numero: linha.get("numero")?,
            serie: linha.get("serie")?,
            chave: linha.get("chave")?,
            imprimivel: linha.get::<_, i64>("imprimivel")? != 0,
            codigo: linha.get("codigo")?,
            mensagem: linha.get("mensagem")?,
            erros: serde_json::from_str(&erros).unwrap_or_default(),
            cpf: linha.get("cpf")?,
            email: linha.get("email")?,
            tentativas: linha.get("tentativas")?,
            atualizado_em: linha.get("atualizado_em")?,
        })
    }
}

pub fn da_venda(banco: &Banco, venda: &str) -> Resultado<Option<NotaLocal>> {
    banco.com(|conexao| {
        conexao
            .query_row("SELECT * FROM nfce WHERE venda = ?1", [venda], NotaLocal::da_linha)
            .optional()
    })
}

fn gravar(banco: &Banco, nota: &mut NotaLocal) -> Resultado<()> {
    nota.atualizado_em = Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string();
    banco.com(|conexao| {
        conexao.execute(
            "INSERT INTO nfce (venda, situacao, nfce_id, numero, serie, chave, imprimivel, codigo, mensagem, erros, cpf, email, tentativas, atualizado_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(venda) DO UPDATE SET situacao = ?2, nfce_id = ?3, numero = ?4, serie = ?5, chave = ?6, imprimivel = ?7,
                codigo = ?8, mensagem = ?9, erros = ?10, cpf = ?11, email = ?12, tentativas = ?13, atualizado_em = ?14",
            rusqlite::params![
                nota.venda,
                nota.situacao.texto(),
                nota.nfce_id,
                nota.numero,
                nota.serie,
                nota.chave,
                nota.imprimivel,
                nota.codigo,
                nota.mensagem,
                serde_json::to_string(&nota.erros).unwrap_or_else(|_| "[]".into()),
                nota.cpf,
                nota.email,
                nota.tentativas,
                nota.atualizado_em,
            ],
        )?;
        Ok(())
    })
}

/// Palavras de balcão para o que o servidor ou a rede devolvem. Sem tradução própria, vale a mensagem do servidor.
fn mensagem_de_balcao(erro: &Erro) -> String {
    match erro.codigo.as_str() {
        "sem_resposta" => "O emissor não respondeu a tempo. A venda está salva e a nota não será duplicada: tente de novo ou, se a SEFAZ estiver fora, emita em contingência.".into(),
        "sem_conexao" => "Sem conexão com o servidor. A venda está salva e a nota fica pendente: quando a internet voltar, emita pela lista de NFC-e com pendência (Alt+G). Não será duplicada.".into(),
        "caixa_nao_sincronizado" => "O caixa ainda não foi enviado ao servidor. Aguarde a sincronização e emita de novo.".into(),
        "nfce_resultado_incerto" => "Não dá para saber se a NFC-e foi emitida. Chame o gerente: ele confere no emissor e libera em Configurações > PDV.".into(),
        _ => erro.mensagem.clone(),
    }
}

/// A emissão só começa depois que a venda subiu pela fila: o servidor não conhece a venda antes disso.
async fn garantir_venda_enviada(banco: &Banco, dispositivo: &mut Dispositivo<'_>, venda: &str) -> Resultado<()> {
    let situacao = || -> Resultado<Option<String>> {
        banco.com(|conexao| {
            conexao
                .query_row("SELECT situacao FROM fila WHERE id = ?1", [venda], |linha| linha.get(0))
                .optional()
        })
    };
    match situacao()?.as_deref() {
        None => return Err(Erro::novo("venda_desconhecida", "Esta venda não está registrada neste computador.")),
        Some("confirmada") => return Ok(()),
        Some("recusada") => {
            return Err(Erro::novo("venda_recusada", "O servidor não aceitou esta venda, então não há NFC-e para emitir."));
        }
        _ => {}
    }
    fila::enviar(banco, dispositivo).await.map_err(|erro| {
        if erro.codigo == "sem_sinal" || erro.codigo == "sem_conexao" {
            Erro::novo("venda_nao_enviada", "Sem conexão: a venda ainda não foi enviada ao servidor. A NFC-e sai quando a internet voltar.")
        } else {
            erro
        }
    })?;
    match situacao()?.as_deref() {
        Some("confirmada") => Ok(()),
        _ => Err(Erro::novo("venda_nao_enviada", "A venda ainda não foi aceita pelo servidor. Aguarde a sincronização e emita de novo.")),
    }
}

/// CPF/CNPJ (só dígitos, com os verificadores conferidos) e e-mail do consumidor, ambos opcionais.
fn dados_do_consumidor(cpf: Option<&str>, email: Option<&str>) -> Resultado<(Option<String>, Option<String>)> {
    let digitos: String = cpf.unwrap_or("").chars().filter(char::is_ascii_digit).collect();
    let cpf = match digitos.len() {
        0 => None,
        11 | 14 if cliente::documento_confere(&digitos) => Some(digitos),
        11 | 14 => return Err(Erro::novo("documento_invalido", "O CPF ou CNPJ informado não é válido. Confira os números.")),
        _ => return Err(Erro::novo("documento_invalido", "O documento precisa ser um CPF (11 dígitos) ou CNPJ (14).")),
    };
    let email = email.map(str::trim).filter(|texto| !texto.is_empty());
    if let Some(email) = email {
        let valido = email.len() <= 60
            && email.split_once('@').is_some_and(|(usuario, dominio)| !usuario.is_empty() && dominio.contains('.') && !dominio.ends_with('.'))
            && !email.contains(' ');
        if !valido {
            return Err(Erro::novo("email_invalido", "O e-mail informado não parece válido (máximo de 60 caracteres)."));
        }
    }
    Ok((cpf, email.map(str::to_string)))
}

/// Pede ao servidor a NFC-e da venda e guarda o desfecho. Uma nota já emitida volta como está, sem nova chamada; uma cancelada pode ser emitida de novo.
/// Recusa do emissor não é erro: devolve a nota `rejeitada` com o motivo, e o operador corrige e tenta de novo.
pub async fn emitir(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
    venda: &str,
    cpf: Option<&str>,
    email: Option<&str>,
    motivo_da_contingencia: Option<&str>,
) -> Resultado<NotaLocal> {
    let motivo = motivo_da_contingencia.map(str::trim).filter(|texto| !texto.is_empty());
    if let Some(motivo) = motivo {
        if !(15..=255).contains(&motivo.chars().count()) {
            return Err(Erro::novo("motivo_invalido", "Descreva o motivo da contingência com 15 a 255 caracteres."));
        }
    }
    let atual = da_venda(banco, venda)?;
    // A cancelada não vale mais: a venda pode receber outra nota.
    if let Some(nota) = atual.as_ref().filter(|nota| nota.situacao.tem_nota() && nota.situacao != Situacao::Cancelada) {
        return Ok(nota.clone());
    }
    let (cpf, email) = dados_do_consumidor(cpf, email)?;
    garantir_venda_enviada(banco, dispositivo, venda).await?;

    let mut nota = atual.unwrap_or_else(|| NotaLocal::nova(venda));
    nota.situacao = Situacao::Emitindo;
    nota.tentativas += 1;
    nota.cpf = cpf;
    nota.email = email;
    nota.codigo = None;
    nota.mensagem = None;
    nota.erros.clear();
    gravar(banco, &mut nota)?;

    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    let (cpf, email) = (nota.cpf.clone(), nota.email.clone());
    let resposta = dispositivo
        .chamar(banco, api, |token| {
            let (cpf, email) = (cpf.clone(), email.clone());
            async move { api.emitir_nfce(&token, operador, venda, cpf.as_deref(), email.as_deref(), motivo).await }
        })
        .await;

    match resposta {
        Ok(Ok(emitida)) => aplicar_emitida(&mut nota, emitida),
        Ok(Err(recusa)) => aplicar_recusa(&mut nota, recusa),
        Err(erro) => {
            nota.codigo = Some(erro.codigo.clone());
            nota.mensagem = Some(mensagem_de_balcao(&erro));
            nota.situacao = match erro.codigo.as_str() {
                "nfce_resultado_incerto" => Situacao::Incerta,
                // Outra emissão da mesma venda está rodando: a resposta chega pela consulta.
                "nfce_em_andamento" => Situacao::Emitindo,
                _ => Situacao::Pendente,
            };
            gravar(banco, &mut nota)?;
            return Err(Erro::novo(erro.codigo, nota.mensagem.clone().unwrap_or_default()));
        }
    }
    gravar(banco, &mut nota)?;
    Ok(nota)
}

fn aplicar_emitida(nota: &mut NotaLocal, emitida: NotaEmitida) {
    nota.situacao = if emitida.contingencia { Situacao::Contingencia } else { Situacao::Autorizada };
    nota.nfce_id = Some(emitida.id);
    nota.numero = emitida.numero;
    nota.serie = emitida.serie;
    nota.chave = emitida.chave;
    nota.imprimivel = emitida.imprimivel;
    nota.mensagem = emitida
        .contingencia
        .then(|| "Emitida em contingência: será transmitida à SEFAZ assim que o serviço voltar. Imprima a nota normalmente.".to_string());
}

fn aplicar_recusa(nota: &mut NotaLocal, recusa: RecusaDaNfce) {
    nota.situacao = Situacao::Rejeitada;
    nota.codigo = Some(recusa.codigo);
    nota.mensagem = Some(recusa.mensagem);
    nota.erros = recusa.erros;
}

fn com_id(banco: &Banco, venda: &str) -> Resultado<(NotaLocal, i64)> {
    let nota = da_venda(banco, venda)?
        .ok_or_else(|| Erro::novo("nfce_inexistente", "Esta venda ainda não tem NFC-e emitida."))?;
    let id = nota
        .nfce_id
        .ok_or_else(|| Erro::novo("nfce_inexistente", "Esta venda ainda não tem NFC-e emitida."))?;
    Ok((nota, id))
}

/// Pergunta ao servidor como a nota está (por exemplo, depois de uma contingência ser transmitida).
pub async fn consultar(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
    venda: &str,
) -> Resultado<NotaLocal> {
    let (mut nota, id) = com_id(banco, venda)?;
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    let situacao = dispositivo
        .chamar(banco, api, |token| async move { api.nfce(&token, operador, id).await })
        .await?;

    aplicar_situacao(&mut nota, situacao);
    gravar(banco, &mut nota)?;
    Ok(nota)
}

fn aplicar_situacao(nota: &mut NotaLocal, situacao: SituacaoDaNota) {
    nota.numero = situacao.numero;
    nota.serie = situacao.serie;
    nota.chave = situacao.chave.clone();
    nota.imprimivel = situacao.tem_danfe;
    nota.erros.clear();
    nota.situacao = match (situacao.status.as_str(), situacao.contingencia) {
        ("AUTORIZADO", _) => Situacao::Autorizada,
        ("CANCELADO", _) => Situacao::Cancelada,
        ("REJEITADO" | "DENEGADA", _) => Situacao::Rejeitada,
        ("EM PROCESSAMENTO", true) => Situacao::Contingencia,
        _ => Situacao::Emitindo,
    };
    nota.mensagem = match nota.situacao {
        Situacao::Rejeitada => Some(situacao.mensagem.unwrap_or_else(|| "A SEFAZ rejeitou a nota.".into())),
        Situacao::Contingencia => Some("Em contingência: aguardando a transmissão à SEFAZ.".into()),
        Situacao::Emitindo => Some("A SEFAZ ainda não respondeu. Consulte de novo em instantes.".into()),
        _ => None,
    };
}

/// Guarda a nota que o servidor tem para a venda, mesmo que ela tenha sido emitida ou cancelada pelo sistema web.
pub fn receber_do_servidor(banco: &Banco, venda: &str, situacao: SituacaoDaNota) -> Resultado<()> {
    // Rascunho ainda não enviado à SEFAZ não muda o que o caixa sabe.
    if situacao.status == "EM CADASTRO" {
        return Ok(());
    }
    let mut nota = da_venda(banco, venda)?.unwrap_or_else(|| NotaLocal::nova(venda));
    nota.nfce_id = Some(situacao.id);
    nota.codigo = None;
    aplicar_situacao(&mut nota, situacao);
    gravar(banco, &mut nota)
}

/// Por que a venda ainda não pode ser cancelada por causa da nota (`None`: pode). Só a nota autorizada tem saída
/// (cancelá-la antes); as demais pedem espera ou o gerente.
pub fn impedimento_do_cancelamento(situacao: Situacao) -> Option<Erro> {
    match situacao {
        Situacao::Autorizada => Some(Erro::novo("nfce_em_vigor", "Esta venda tem NFC-e autorizada. Cancele a nota antes de cancelar a venda.")),
        Situacao::Contingencia => Some(Erro::novo(
            "nfce_em_contingencia",
            "A NFC-e desta venda está em contingência. Transmita as notas (Alt+K) e, depois de autorizada, cancele a nota e a venda.",
        )),
        Situacao::Emitindo => Some(Erro::novo("nfce_em_andamento", "A NFC-e desta venda está sendo emitida. Consulte a nota antes de cancelar a venda.")),
        Situacao::Incerta => Some(Erro::novo(
            "nfce_resultado_incerto",
            "Não dá para saber se a NFC-e desta venda saiu. Chame o gerente: ele confere no emissor e libera em Configurações > PDV.",
        )),
        Situacao::Pendente | Situacao::Rejeitada | Situacao::Cancelada => None,
    }
}

/// Cancela a NFC-e autorizada (permissão de cancelar nota no servidor; só notas deste terminal). Justificativa de 15 a 255 caracteres.
pub async fn cancelar(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
    venda: &str,
    justificativa: &str,
) -> Resultado<NotaLocal> {
    let justificativa = justificativa.trim();
    let tamanho = justificativa.chars().count();
    if !(15..=255).contains(&tamanho) {
        return Err(Erro::novo("justificativa_invalida", "A justificativa do cancelamento precisa ter de 15 a 255 caracteres."));
    }
    let (mut nota, id) = com_id(banco, venda)?;
    if nota.situacao == Situacao::Cancelada {
        return Ok(nota);
    }
    if nota.situacao != Situacao::Autorizada {
        return Err(Erro::novo("nota_nao_autorizada", "Só uma NFC-e autorizada pode ser cancelada."));
    }
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    let situacao: SituacaoDaNota = dispositivo
        .chamar(banco, api, |token| async move { api.cancelar_nfce(&token, operador, id, justificativa).await })
        .await?;
    if situacao.status == "CANCELADO" {
        nota.situacao = Situacao::Cancelada;
        nota.mensagem = Some(justificativa.to_string());
        gravar(banco, &mut nota)?;
    }
    Ok(nota)
}

/// Arquivo da nota para imprimir ou guardar: `danfe` (PDF) ou `xml`.
pub async fn arquivo(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
    venda: &str,
    tipo: &str,
) -> Resultado<Vec<u8>> {
    if !matches!(tipo, "danfe" | "xml") {
        return Err(Erro::novo("arquivo_invalido", "Escolha o DANFE (PDF) ou o XML."));
    }
    let (_, id) = com_id(banco, venda)?;
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    dispositivo
        .chamar(banco, api, |token| async move { api.arquivo_da_nfce(&token, operador, id, tipo).await })
        .await
}

/// O que o gerente altera no caixa. `csc` em branco mantém o que o servidor já guarda.
#[derive(Debug, Clone, Deserialize)]
pub struct DadosDaConfiguracaoNfce {
    pub ativo: bool,
    pub serie: Option<i64>,
    pub proximo_numero: Option<i64>,
    pub csc_id: Option<String>,
    pub csc: Option<String>,
}

impl DadosDaConfiguracaoNfce {
    /// Mesmas regras do servidor, para o erro aparecer antes de ir à rede. Desligada, só o interruptor importa.
    pub fn validar(&self, atual: &ConfiguracaoNfce) -> Resultado<()> {
        if !self.ativo {
            return Ok(());
        }
        let recusa = |mensagem: &str| Err(Erro::novo("configuracao_invalida", mensagem));
        match self.serie {
            None => return recusa("Informe a série da NFC-e."),
            Some(serie) if !(1..=999).contains(&serie) => {
                return recusa("A série da NFC-e vai de 1 a 999.");
            }
            _ => {}
        }
        match self.proximo_numero {
            None => return recusa("Informe o próximo número da NFC-e."),
            Some(numero) if !(1..=999_999_999).contains(&numero) => {
                return recusa("O próximo número da NFC-e vai de 1 a 999.999.999.");
            }
            _ => {}
        }
        if self.csc_id.as_deref().map(str::trim).unwrap_or("").is_empty() {
            return recusa("Informe o ID do CSC da NFC-e.");
        }
        if self.csc_id.as_deref().map(|id| id.trim().chars().count()).unwrap_or(0) > 10 {
            return recusa("O ID do CSC pode ter no máximo 10 caracteres.");
        }
        let csc_novo = self.csc.as_deref().map(str::trim).unwrap_or("");
        if csc_novo.is_empty() && !atual.csc_preenchido {
            return recusa("Informe o CSC da NFC-e (pegue no portal da SEFAZ do seu estado).");
        }
        Ok(())
    }

    fn para_o_servidor(&self) -> serde_json::Value {
        json!({
            "nfce_ativo": self.ativo,
            "nfce_serie": self.serie,
            "nfce_numero": self.proximo_numero,
            "nfce_csc_id": self.csc_id.as_deref().map(str::trim),
            "nfce_csc": self.csc.as_deref().map(str::trim).unwrap_or(""),
        })
    }
}

pub async fn ler_configuracao(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
) -> Resultado<ConfiguracaoNfce> {
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    dispositivo
        .chamar(banco, api, |token| async move {
            api.nfce_configuracao(&token, operador).await
        })
        .await
}

pub async fn salvar_configuracao(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
    dados: &DadosDaConfiguracaoNfce,
) -> Resultado<ConfiguracaoNfce> {
    let atual = ler_configuracao(banco, dispositivo, sessao).await?;
    if !atual.pode_editar {
        return Err(Erro::novo(
            "sem_permissao",
            "Seu usuário não pode alterar as configurações fiscais. Peça a um gerente.",
        ));
    }
    dados.validar(&atual)?;

    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    let corpo = dados.para_o_servidor();
    dispositivo
        .chamar(banco, api, |token| {
            let corpo = corpo.clone();
            async move { api.salvar_nfce_configuracao(&token, operador, &corpo).await }
        })
        .await
}

/// Pasta onde ficam os DANFE baixados, ao lado do banco. Reimprimir uma nota autorizada não precisa de internet.
fn pasta_dos_danfe(pasta: &Path) -> PathBuf {
    pasta.join("nfce")
}

/// Nome do arquivo: a chave tem 44 dígitos; qualquer outra coisa não vira nome de arquivo.
/// Cada fase da nota tem o seu PDF (o da contingência é substituído quando a SEFAZ autoriza, e o do cancelamento
/// é outro), então uma cópia velha nunca passa por a atual.
fn arquivo_do_danfe(pasta: &Path, chave: &str, situacao: Situacao) -> Resultado<PathBuf> {
    if chave.len() != 44 || !chave.chars().all(|c| c.is_ascii_digit()) {
        return Err(Erro::novo("nfce_inexistente", "A chave da NFC-e não é válida."));
    }
    let fase = match situacao {
        Situacao::Contingencia => "-contingencia",
        Situacao::Cancelada => "-cancelada",
        _ => "",
    };
    Ok(pasta_dos_danfe(pasta).join(format!("{chave}{fase}.pdf")))
}

fn gravar_no_disco(pasta: &Path, destino: &Path, bytes: &[u8]) -> Resultado<()> {
    std::fs::create_dir_all(pasta_dos_danfe(pasta))
        .map_err(|e| Erro::novo("disco", format!("Não foi possível criar a pasta das notas: {e}")))?;
    // Grava inteiro num arquivo temporário e renomeia: um corte de energia não deixa arquivo pela metade.
    let mut nome = destino.as_os_str().to_owned();
    nome.push(".tmp");
    let temporario = PathBuf::from(nome);
    std::fs::write(&temporario, bytes)
        .and_then(|()| std::fs::rename(&temporario, destino))
        .map_err(|e| Erro::novo("disco", format!("Não foi possível guardar o arquivo da nota: {e}")))
}

/// Guarda no computador o DANFE e o XML da nota assim que ela sai, sem atrapalhar a venda se falhar: a cópia local
/// deixa reimprimir sem internet e serve de backup do XML. Nunca devolve erro.
pub async fn guardar_arquivos(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
    pasta: &Path,
    venda: &str,
) {
    let Ok(Some(nota)) = da_venda(banco, venda) else { return };
    if !matches!(nota.situacao, Situacao::Autorizada | Situacao::Contingencia | Situacao::Cancelada) {
        return;
    }
    let _ = danfe_em_disco(banco, dispositivo, sessao, pasta, venda).await;
    let Some(chave) = nota.chave.as_deref() else { return };
    let fase = match nota.situacao {
        Situacao::Contingencia => "-contingencia",
        Situacao::Cancelada => "-cancelada",
        _ => "",
    };
    if let Ok(bytes) = arquivo(banco, dispositivo, sessao, venda, "xml").await {
        let _ = gravar_no_disco(pasta, &pasta_dos_danfe(pasta).join(format!("{chave}{fase}.xml")), &bytes);
    }
}

/// Deixa o DANFE da nota em disco e devolve o caminho. O que já está no computador não é baixado de novo.
pub async fn danfe_em_disco(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
    pasta: &Path,
    venda: &str,
) -> Resultado<PathBuf> {
    let (nota, _) = com_id(banco, venda)?;
    let destino = arquivo_do_danfe(
        pasta,
        nota.chave.as_deref().ok_or_else(|| Erro::novo("nfce_inexistente", "Esta nota ainda não tem chave de acesso."))?,
        nota.situacao,
    )?;
    // Já está no computador: abre na hora, sem rede (contingência e cancelamento têm arquivo próprio).
    if destino.is_file() {
        return Ok(destino);
    }
    if !matches!(nota.situacao, Situacao::Autorizada | Situacao::Contingencia | Situacao::Cancelada) {
        return Err(Erro::novo("nfce_sem_danfe", "Só dá para imprimir a NFC-e depois de emitida."));
    }
    let bytes = match arquivo(banco, dispositivo, sessao, venda, "danfe").await {
        Ok(bytes) => bytes,
        Err(erro) if erro.codigo == "sem_conexao" => {
            return Err(Erro::novo(
                "sem_conexao",
                "Sem conexão para buscar o DANFE. Assim que a internet voltar, imprima de novo pelas vendas do caixa.",
            ));
        }
        Err(erro) if erro.codigo == "arquivo_indisponivel" => {
            return Err(Erro::novo("arquivo_indisponivel", "O DANFE ainda não está disponível. Tente de novo em instantes."));
        }
        Err(erro) => return Err(erro),
    };
    if !bytes.starts_with(b"%PDF") {
        return Err(Erro::novo("arquivo_invalido", "O servidor não entregou um PDF. Tente de novo."));
    }
    gravar_no_disco(pasta, &destino, &bytes)?;
    Ok(destino)
}

/// Notas da empresa em contingência esperando a SEFAZ (todas as máquinas: a obrigação é da empresa).
pub async fn situacao_da_contingencia(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
) -> Resultado<SituacaoDaContingencia> {
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    dispositivo
        .chamar(banco, api, |token| async move { api.contingencia(&token, operador).await })
        .await
}

/// Manda transmitir todas as notas em contingência e atualiza as notas deste computador que já mudaram de situação.
pub async fn transmitir_contingencia(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
) -> Resultado<ResultadoDaTransmissao> {
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    let resultado = dispositivo
        .chamar(banco, api, |token| async move { api.transmitir_contingencia(&token, operador).await })
        .await?;
    atualizar_notas_em_contingencia(banco, dispositivo, sessao).await;
    Ok(resultado)
}

/// Consulta uma nota da lista da empresa no emissor (ela pode ser de outro computador).
pub async fn consultar_da_contingencia(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
    id: i64,
) -> Resultado<ResultadoDaConsulta> {
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    let resultado = dispositivo
        .chamar(banco, api, |token| async move { api.consultar_contingencia(&token, operador, id).await })
        .await?;
    atualizar_notas_em_contingencia(banco, dispositivo, sessao).await;
    Ok(resultado)
}

/// Releitura das notas locais ainda em contingência (no máximo 20 por vez), sem nunca falhar: é só acabamento.
async fn atualizar_notas_em_contingencia(banco: &Banco, dispositivo: &mut Dispositivo<'_>, sessao: &SessaoAberta) {
    let vendas: Vec<String> = banco
        .com(|conexao| {
            let mut consulta = conexao.prepare("SELECT venda FROM nfce WHERE situacao = 'contingencia' AND nfce_id IS NOT NULL ORDER BY atualizado_em LIMIT 20")?;
            let linhas = consulta.query_map([], |linha| linha.get::<_, String>(0))?;
            linhas.collect::<rusqlite::Result<Vec<String>>>()
        })
        .unwrap_or_default();
    for venda in vendas {
        let _ = consultar(banco, dispositivo, sessao, &venda).await;
    }
}

/// Minutos sem desfecho a partir dos quais uma emissão "em andamento" é tratada como interrompida
/// (o aplicativo fechou ou a rede caiu no meio da chamada). Repetir é seguro: o servidor não duplica a nota.
const MINUTOS_PARA_INTERROMPIDA: i64 = 2;

/// Por que a nota está na central e o que o operador pode fazer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Motivo {
    /// Não saiu (sem conexão, venda sem subir): pode tentar de novo.
    NaoSaiu,
    /// A chamada ficou pela metade: pode tentar de novo, sem risco de duplicar.
    Interrompida,
    /// A SEFAZ recusou: corrigir o cadastro e tentar de novo.
    Rejeitada,
    /// Ninguém sabe se saiu: só o gerente resolve, no painel web.
    Incerta,
    /// Política "automática" e a venda ficou sem nenhuma tentativa (sem conexão na hora, aplicativo fechado):
    /// a nota ainda não foi pedida. Pode emitir agora.
    SemNota,
}

#[derive(Debug, Clone, Serialize)]
pub struct Pendencia {
    pub venda: String,
    pub numero_local: i64,
    pub ocorrido_em: String,
    pub total: String,
    pub motivo: Motivo,
    /// Código do servidor (`nfce_certificado`, `nfce_token_invalido`...): decide a orientação na tela.
    pub codigo: Option<String>,
    pub mensagem: Option<String>,
    pub erros: Vec<String>,
    pub tentativas: i64,
    pub cpf: Option<String>,
    pub email: Option<String>,
    pub atualizado_em: String,
    /// Horas desde a venda: a nota emitida muito depois da venda é problema fiscal e o operador precisa ver isso.
    pub horas: i64,
    /// Dá para tentar de novo sozinho (`incerta` não: precisa do gerente).
    pub pode_tentar_de_novo: bool,
}

/// Notas deste computador que não chegaram a bom termo, da mais antiga para a mais nova. Só lê o banco local.
pub fn pendencias(banco: &Banco) -> Resultado<Vec<Pendencia>> {
    let mut pendencias = banco.com(|conexao| {
        let mut consulta = conexao.prepare(
            "SELECT n.venda, n.situacao, n.codigo, n.mensagem, n.erros, n.tentativas, n.cpf, n.email, n.atualizado_em,
                    f.sequencia, COALESCE(json_extract(f.operacao, '$.ocorrido_em'), ''),
                    COALESCE(json_extract(f.operacao, '$.dados.valor'), '0.00'),
                    (julianday('now') - julianday(n.atualizado_em)) * 1440.0,
                    (julianday('now') - julianday(json_extract(f.operacao, '$.ocorrido_em'))) * 24.0
             FROM nfce n LEFT JOIN fila f ON f.id = n.venda
             WHERE n.situacao IN ('pendente', 'emitindo', 'rejeitada', 'incerta')
             ORDER BY n.atualizado_em",
        )?;
        let linhas = consulta.query_map([], |linha| {
            let situacao = Situacao::de(&linha.get::<_, String>(1)?);
            let minutos: Option<f64> = linha.get(12)?;
            let erros: String = linha.get(4)?;
            Ok((situacao, minutos.unwrap_or(f64::MAX), Pendencia {
                venda: linha.get(0)?,
                numero_local: linha.get::<_, Option<i64>>(9)?.unwrap_or(0),
                ocorrido_em: linha.get(10)?,
                total: linha.get(11)?,
                motivo: Motivo::NaoSaiu,
                codigo: linha.get(2)?,
                mensagem: linha.get(3)?,
                erros: serde_json::from_str(&erros).unwrap_or_default(),
                tentativas: linha.get(5)?,
                cpf: linha.get(6)?,
                email: linha.get(7)?,
                atualizado_em: linha.get(8)?,
                horas: linha.get::<_, Option<f64>>(13)?.unwrap_or(0.0).max(0.0) as i64,
                pode_tentar_de_novo: true,
            }))
        })?;
        let mut pendencias = Vec::new();
        for linha in linhas {
            let (situacao, minutos, mut pendencia) = linha?;
            pendencia.motivo = match situacao {
                Situacao::Rejeitada => Motivo::Rejeitada,
                Situacao::Incerta => Motivo::Incerta,
                Situacao::Emitindo if minutos >= MINUTOS_PARA_INTERROMPIDA as f64 => Motivo::Interrompida,
                // Emissão que ainda está rodando agora não é pendência.
                Situacao::Emitindo => continue,
                _ => Motivo::NaoSaiu,
            };
            pendencia.pode_tentar_de_novo = pendencia.motivo != Motivo::Incerta;
            pendencias.push(pendencia);
        }
        Ok(pendencias)
    })?;
    if configuracao::ler(banco)?.nfce == PoliticaNfce::Automatica {
        pendencias.extend(vendas_sem_nota(banco)?);
        pendencias.sort_by(|a, b| a.atualizado_em.cmp(&b.atualizado_em));
    }
    Ok(pendencias)
}

/// Vendas deste computador que a política automática manda emitir e que nunca chegaram a tentar (a emissão do diálogo
/// cria a linha em `nfce` no primeiro instante, por isso só entram vendas com mais de 2 minutos). Cancelada não conta.
fn vendas_sem_nota(banco: &Banco) -> Resultado<Vec<Pendencia>> {
    banco.com(|conexao| {
        let mut consulta = conexao.prepare(
            "SELECT f.id, f.sequencia, COALESCE(json_extract(f.operacao, '$.ocorrido_em'), ''),
                    COALESCE(json_extract(f.operacao, '$.dados.valor'), '0.00'),
                    (julianday('now') - julianday(json_extract(f.operacao, '$.ocorrido_em'))) * 24.0
             FROM fila f
             WHERE json_extract(f.operacao, '$.tipo') = 'venda.registrar' AND f.situacao <> 'recusada'
               AND (julianday('now') - julianday(json_extract(f.operacao, '$.ocorrido_em'))) * 1440.0 >= ?1
               AND NOT EXISTS (SELECT 1 FROM nfce n WHERE n.venda = f.id)
               AND NOT EXISTS (SELECT 1 FROM fila c WHERE c.situacao <> 'recusada'
                               AND json_extract(c.operacao, '$.tipo') = 'venda.cancelar' AND json_extract(c.operacao, '$.dados.venda') = f.id)
             ORDER BY f.sequencia",
        )?;
        let linhas = consulta.query_map([MINUTOS_PARA_INTERROMPIDA], |linha| {
            let ocorrido_em: String = linha.get(2)?;
            Ok(Pendencia {
                venda: linha.get(0)?,
                numero_local: linha.get(1)?,
                total: linha.get(3)?,
                motivo: Motivo::SemNota,
                codigo: None,
                mensagem: None,
                erros: Vec::new(),
                tentativas: 0,
                cpf: None,
                email: None,
                atualizado_em: ocorrido_em.clone(),
                horas: linha.get::<_, Option<f64>>(4)?.unwrap_or(0.0).max(0.0) as i64,
                ocorrido_em,
                pode_tentar_de_novo: true,
            })
        })?;
        linhas.collect()
    })
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ResultadoDoReenvio {
    pub tentadas: usize,
    pub emitidas: usize,
    pub rejeitadas: usize,
    /// Falharam por rede ou bloqueio e continuam na central.
    pub falharam: usize,
    /// Parou no meio porque o servidor não respondeu: o resto fica para depois.
    pub interrompido: bool,
    pub mensagem: String,
}

/// Tenta de novo, uma a uma, as notas que não saíram ou ficaram pela metade. As rejeitadas ficam de fora (precisam de
/// correção antes) e as incertas também (só o gerente libera). Para na primeira falta de conexão.
pub async fn reenviar_pendentes(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
) -> Resultado<(ResultadoDoReenvio, Vec<String>)> {
    let alvo: Vec<Pendencia> = pendencias(banco)?
        .into_iter()
        .filter(|pendencia| matches!(pendencia.motivo, Motivo::NaoSaiu | Motivo::Interrompida | Motivo::SemNota))
        .collect();
    let mut resultado = ResultadoDoReenvio::default();
    let mut emitidas = Vec::new();
    for pendencia in alvo {
        resultado.tentadas += 1;
        match emitir(banco, dispositivo, sessao, &pendencia.venda, pendencia.cpf.as_deref(), pendencia.email.as_deref(), None).await {
            Ok(nota) if nota.situacao == Situacao::Rejeitada => resultado.rejeitadas += 1,
            Ok(nota) if nota.situacao.tem_nota() => {
                resultado.emitidas += 1;
                emitidas.push(nota.venda);
            }
            Ok(_) => resultado.falharam += 1,
            Err(erro) => {
                resultado.falharam += 1;
                if matches!(erro.codigo.as_str(), "sem_conexao" | "sem_resposta") {
                    resultado.interrompido = true;
                    break;
                }
            }
        }
    }
    resultado.mensagem = if resultado.tentadas == 0 {
        "Nenhuma NFC-e para tentar de novo.".into()
    } else {
        format!(
            "{} emitida(s), {} rejeitada(s), {} que não saiu(saíram){}.",
            resultado.emitidas,
            resultado.rejeitadas,
            resultado.falharam,
            if resultado.interrompido { "; parei porque o servidor não respondeu" } else { "" }
        )
    };
    Ok((resultado, emitidas))
}

const PRODUTOS_INCOMPLETOS: &str = "nfce_produtos_incompletos";

/// Produtos que a NFC-e rejeitaria por cadastro fiscal incompleto, para avisar antes da venda. Pergunta ao servidor e
/// guarda a resposta; sem conexão (ou com erro), vale a última lista guardada. Política "sem NFC-e": nada a avisar.
pub async fn produtos_incompletos(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
) -> Resultado<Vec<ProdutoIncompleto>> {
    if configuracao::ler(banco)?.nfce == PoliticaNfce::Nao {
        return Ok(Vec::new());
    }
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    let resposta = dispositivo
        .chamar(banco, api, |token| async move { api.nfce_produtos_incompletos(&token, operador).await })
        .await;
    match resposta {
        Ok(lista) => {
            banco.gravar(PRODUTOS_INCOMPLETOS, &lista)?;
            Ok(lista.produtos)
        }
        // Aviso é cortesia: nunca atrapalha a venda.
        Err(_) => Ok(banco.ler::<ProdutosIncompletos>(PRODUTOS_INCOMPLETOS)?.unwrap_or_default().produtos),
    }
}
