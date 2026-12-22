//! NFC-e. A nota é emitida pelo servidor (IntegraNotas): o terminal pede, mostra o resultado e deixa o gerente
//! conferir e acertar a configuração (série, próximo número, CSC). Certificado, token e ambiente só mudam no sistema web.

use serde::Deserialize;
use serde_json::json;

use crate::{
    api::{Api, ConfiguracaoNfce},
    ativacao::{self, Dispositivo},
    banco::Banco,
    erro::{Erro, Resultado},
    sessao::SessaoAberta,
};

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
