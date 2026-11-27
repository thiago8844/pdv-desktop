//! Login do operador no terminal. A sessão fica só na memória: ao reabrir o aplicativo, a senha é pedida de novo.

use serde::Serialize;

use crate::{
    api::{Api, Operador, Permissoes, Pessoa},
    ativacao::{self, Dispositivo},
    banco::Banco,
    erro::{Erro, Resultado},
};

pub struct SessaoAberta {
    token: String,
    pub operador: OperadorLogado,
}

/// O que a interface recebe. O token não sai do núcleo.
#[derive(Debug, Clone, Serialize)]
pub struct OperadorLogado {
    pub operador: Pessoa,
    pub permissoes: Permissoes,
    pub desconto_maximo_percentual: String,
}

pub async fn operadores(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
) -> Resultado<Vec<Operador>> {
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    dispositivo
        .chamar(
            banco,
            api,
            |token| async move { api.operadores(&token).await },
        )
        .await
}

pub async fn entrar(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    email: &str,
    senha: &str,
) -> Resultado<SessaoAberta> {
    if senha.is_empty() {
        return Err(Erro::novo("senha_vazia", "Informe a senha."));
    }

    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let sessao = dispositivo
        .chamar(banco, api, |token| async move {
            api.entrar(&token, email, senha).await
        })
        .await?;

    Ok(SessaoAberta {
        token: sessao.token,
        operador: OperadorLogado {
            operador: sessao.operador,
            permissoes: sessao.permissoes,
            desconto_maximo_percentual: sessao.desconto_maximo_percentual,
        },
    })
}

/// Avisa o servidor. Sem conexão, o token apenas vence sozinho.
pub async fn sair(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
) -> Resultado<()> {
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let token_do_operador = sessao.token.as_str();
    dispositivo
        .chamar(banco, api, |token| async move {
            api.sair(&token, token_do_operador).await
        })
        .await
}
