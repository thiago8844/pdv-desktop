use serde::Serialize;

/// Erro que chega à tela: o `codigo` decide o comportamento e a `mensagem` é mostrada ao operador.
#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[error("{mensagem}")]
pub struct Erro {
    pub codigo: String,
    pub mensagem: String,
}

impl Erro {
    pub fn novo(codigo: impl Into<String>, mensagem: impl Into<String>) -> Self {
        Self {
            codigo: codigo.into(),
            mensagem: mensagem.into(),
        }
    }
}

impl From<rusqlite::Error> for Erro {
    fn from(erro: rusqlite::Error) -> Self {
        Self::novo(
            "banco_local",
            format!("Falha no banco de dados do computador: {erro}"),
        )
    }
}

impl From<serde_json::Error> for Erro {
    fn from(erro: serde_json::Error) -> Self {
        Self::novo(
            "dados_invalidos",
            format!("Dados em formato inesperado: {erro}"),
        )
    }
}

pub type Resultado<T> = Result<T, Erro>;
