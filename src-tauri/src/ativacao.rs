//! Liberação deste computador como terminal de um caixa e atualização dos dados dele.

use std::time::{SystemTime, UNIX_EPOCH};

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
pub async fn atualizar(banco: &Banco, cofre: &dyn Cofre) -> Resultado<()> {
    let mut vinculo = banco
        .ler::<Vinculo>(VINCULO)?
        .ok_or_else(|| Erro::novo("nao_ativado", "Este computador ainda não foi liberado."))?;
    let api = Api::nova(&vinculo.url)?;

    let token = match token_do_dispositivo(&api, cofre, &vinculo.dispositivo_id).await {
        Ok(token) => token,
        Err(erro) => {
            if erro.codigo == "dispositivo_revogado" {
                vinculo.revogado = true;
                banco.gravar(VINCULO, &vinculo)?;
            }
            return Err(erro);
        }
    };

    let dados = api.terminal(&token).await?;
    if let Ok(terminal) = serde_json::from_value::<Terminal>(dados["terminal"].clone()) {
        vinculo.terminal = terminal;
        banco.gravar(VINCULO, &vinculo)?;
    }
    banco.gravar(DADOS_DO_TERMINAL, &dados)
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

fn mensagem_do_token(dispositivo_id: &str, instante_ms: i64) -> String {
    format!("pdv-token-v1\n{dispositivo_id}\n{instante_ms}")
}

fn agora_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod testes;
