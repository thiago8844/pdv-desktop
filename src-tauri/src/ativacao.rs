//! Liberação deste computador como terminal de um caixa e atualização dos dados dele.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, SigningKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    api::{Api, PROTOCOLO, Terminal},
    banco::Banco,
    chave,
    cofre::Cofre,
    erro::{Erro, Resultado},
};

const VINCULO: &str = "vinculo";
const DADOS_DO_TERMINAL: &str = "dados_do_terminal";
/// Margem antes da uma hora do servidor.
const VALIDADE_DO_TOKEN: Duration = Duration::from_secs(50 * 60);

/// O que identifica este computador no servidor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vinculo {
    pub url: String,
    pub dispositivo_id: String,
    pub terminal: Terminal,
    pub chave_publica_servidor: String,
    #[serde(default)]
    pub revogado: bool,
}

/// O que a tela precisa saber. `dados` é a última resposta de `GET /terminal`, disponível sem internet.
#[derive(Debug, Serialize)]
pub struct EstadoDoTerminal {
    pub url: String,
    pub terminal: Terminal,
    pub revogado: bool,
    pub dados: Option<Value>,
}

pub fn vinculo(banco: &Banco) -> Resultado<Vinculo> {
    banco
        .ler::<Vinculo>(VINCULO)?
        .ok_or_else(|| Erro::novo("nao_ativado", "Este computador ainda não foi liberado."))
}

/// Revogado no painel: só uma nova ativação resolve.
pub fn marcar_revogado(banco: &Banco) -> Resultado<()> {
    let mut vinculo = vinculo(banco)?;
    vinculo.revogado = true;
    banco.gravar(VINCULO, &vinculo)
}

pub fn estado(banco: &Banco) -> Resultado<Option<EstadoDoTerminal>> {
    let Some(vinculo) = banco.ler::<Vinculo>(VINCULO)? else {
        return Ok(None);
    };

    Ok(Some(EstadoDoTerminal {
        url: vinculo.url,
        terminal: vinculo.terminal,
        revogado: vinculo.revogado,
        dados: banco.ler(DADOS_DO_TERMINAL)?,
    }))
}

pub async fn ativar(
    banco: &Banco,
    cofre: &dyn Cofre,
    texto: &str,
    nome_maquina: &str,
    permitir_http: bool,
) -> Resultado<()> {
    if banco.ler::<Vinculo>(VINCULO)?.is_some_and(|v| !v.revogado) {
        return Err(Erro::novo(
            "ja_ativado",
            "Este computador já está liberado.",
        ));
    }

    let chave = chave::ler(texto, permitir_http)?;
    let api = Api::nova(&chave.url)?;

    let status = api.status().await?;
    if status.servico != "clickfinancas-pdv" {
        return Err(Erro::novo(
            "endereco_invalido",
            "O endereço da chave não é de um ClickFinanças.",
        ));
    }
    if PROTOCOLO < status.protocolo_minimo || PROTOCOLO > status.protocolo {
        return Err(Erro::novo(
            "protocolo_nao_suportado",
            "Atualize o PDV para continuar.",
        ));
    }

    let mut semente = [0u8; 32];
    getrandom::fill(&mut semente)
        .map_err(|_| Erro::novo("sem_aleatoriedade", "Não foi possível gerar a chave."))?;
    let par = SigningKey::from_bytes(&semente);

    // A chave privada é guardada antes: o código de ativação vale uma vez só, e um cofre com
    // defeito precisa aparecer antes de consumi-lo.
    cofre.guardar(&STANDARD.encode(semente))?;

    let publica = STANDARD.encode(par.verifying_key().to_bytes());
    let nome: String = nome_maquina.chars().take(100).collect();
    let ativacao = api.ativar(&chave.codigo, &publica, &nome).await?;

    banco.apagar(DADOS_DO_TERMINAL)?;
    banco.gravar(
        VINCULO,
        &Vinculo {
            url: chave.url,
            dispositivo_id: ativacao.dispositivo_id,
            terminal: ativacao.terminal,
            chave_publica_servidor: ativacao.chave_publica_servidor,
            revogado: false,
        },
    )
}

/// Baixa os dados do caixa e da empresa. Pode ser repetido a qualquer momento.
pub async fn atualizar(banco: &Banco, dispositivo: &mut Dispositivo<'_>) -> Resultado<()> {
    let mut vinculo = vinculo(banco)?;
    let api = &Api::nova(&vinculo.url)?;
    let dados = dispositivo
        .chamar(
            banco,
            api,
            |token| async move { api.terminal(&token).await },
        )
        .await?;

    if let Ok(terminal) = serde_json::from_value::<Terminal>(dados["terminal"].clone()) {
        vinculo.terminal = terminal;
        banco.gravar(VINCULO, &vinculo)?;
    }
    banco.gravar(DADOS_DO_TERMINAL, &dados)
}

/// Libera o caixa no servidor e esquece o vínculo neste computador. Sem conexão nada muda, senão o
/// painel continuaria mostrando o caixa ocupado.
pub async fn desvincular(banco: &Banco, dispositivo: &mut Dispositivo<'_>) -> Resultado<()> {
    let vinculo = vinculo(banco)?;

    if !vinculo.revogado {
        let api = &Api::nova(&vinculo.url)?;
        let resposta = dispositivo
            .chamar(
                banco,
                api,
                |token| async move { api.desvincular(&token).await },
            )
            .await;
        match resposta {
            // O servidor já não reconhece este computador: resta limpar o que está aqui.
            Err(erro)
                if !matches!(
                    erro.codigo.as_str(),
                    "dispositivo_revogado" | "assinatura_invalida"
                ) =>
            {
                return Err(erro);
            }
            _ => {}
        }
    }

    banco.apagar(VINCULO)?;
    banco.apagar(DADOS_DO_TERMINAL)?;
    dispositivo.token.0 = None;
    // Uma nova liberação grava outra chave por cima, então uma falha aqui não impede nada.
    let _ = dispositivo.cofre.apagar();
    Ok(())
}

/// O token do dispositivo vale uma hora e fica só na memória.
#[derive(Default)]
pub struct TokenGuardado(Option<(String, Instant)>);

/// O necessário para falar com a API em nome deste computador.
pub struct Dispositivo<'a> {
    pub cofre: &'a dyn Cofre,
    pub token: &'a mut TokenGuardado,
}

impl Dispositivo<'_> {
    /// Executa uma chamada autenticada, pedindo um token novo quando o guardado não serve mais.
    pub async fn chamar<T, F>(
        &mut self,
        banco: &Banco,
        api: &Api,
        chamada: impl Fn(String) -> F,
    ) -> Resultado<T>
    where
        F: Future<Output = Resultado<T>>,
    {
        let mut renovado = false;
        let resultado = loop {
            let token = match &self.token.0 {
                Some((token, desde)) if desde.elapsed() < VALIDADE_DO_TOKEN => token.clone(),
                _ => {
                    renovado = true;
                    let dispositivo_id = vinculo(banco)?.dispositivo_id;
                    match token_do_dispositivo(api, self.cofre, &dispositivo_id).await {
                        Ok(token) => {
                            self.token.0 = Some((token.clone(), Instant::now()));
                            token
                        }
                        Err(erro) => break Err(erro),
                    }
                }
            };

            match chamada(token).await {
                Err(erro)
                    if !renovado
                        && matches!(erro.codigo.as_str(), "token_expirado" | "token_invalido") =>
                {
                    self.token.0 = None;
                }
                outro => break outro,
            }
        };

        if resultado
            .as_ref()
            .is_err_and(|erro| erro.codigo == "dispositivo_revogado")
        {
            self.token.0 = None;
            marcar_revogado(banco)?;
        }
        resultado
    }
}

async fn token_do_dispositivo(
    api: &Api,
    cofre: &dyn Cofre,
    dispositivo_id: &str,
) -> Resultado<String> {
    let semente: [u8; 32] = STANDARD
        .decode(cofre.ler()?)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(|| {
            Erro::novo(
                "cofre_indisponivel",
                "A chave deste computador está danificada.",
            )
        })?;
    let par = SigningKey::from_bytes(&semente);
    let mut instante = agora_ms();
    let mut relogio_ajustado = false;

    loop {
        let assinatura = STANDARD.encode(
            par.sign(mensagem_do_token(dispositivo_id, instante).as_bytes())
                .to_bytes(),
        );

        match api.token(dispositivo_id, instante, &assinatura).await {
            Ok(token) => return Ok(token.token),
            // O relógio do computador está fora: assina de novo com o do servidor, uma vez.
            Err(falha) => match falha.agora_ms {
                Some(do_servidor)
                    if !relogio_ajustado && falha.erro.codigo == "instante_invalido" =>
                {
                    instante = do_servidor;
                    relogio_ajustado = true;
                }
                _ => return Err(falha.erro),
            },
        }
    }
}

pub(crate) fn mensagem_do_token(dispositivo_id: &str, instante_ms: i64) -> String {
    format!("pdv-token-v1\n{dispositivo_id}\n{instante_ms}")
}

fn agora_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}
