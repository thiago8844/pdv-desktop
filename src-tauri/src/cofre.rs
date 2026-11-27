use crate::erro::{Erro, Resultado};

const SERVICO: &str = "br.com.clickfinancas.pdv";
const CONTA: &str = "chave-do-dispositivo";

/// Onde fica a chave privada do dispositivo. Ela nunca sai do computador nem vai para o banco local.
pub trait Cofre: Send + Sync {
    fn guardar(&self, segredo: &str) -> Resultado<()>;
    fn ler(&self) -> Resultado<String>;
    fn apagar(&self) -> Resultado<()>;
}

/// Cofre de credenciais do sistema operacional.
pub struct CofreDoSistema;

fn falha(erro: keyring::Error) -> Erro {
    Erro::novo(
        "cofre_indisponivel",
        format!("Não foi possível usar o cofre de senhas do sistema: {erro}"),
    )
}

impl Cofre for CofreDoSistema {
    fn guardar(&self, segredo: &str) -> Resultado<()> {
        keyring::Entry::new(SERVICO, CONTA)
            .and_then(|e| e.set_password(segredo))
            .map_err(falha)
    }

    fn ler(&self) -> Resultado<String> {
        keyring::Entry::new(SERVICO, CONTA)
            .and_then(|e| e.get_password())
            .map_err(falha)
    }

    fn apagar(&self) -> Resultado<()> {
        keyring::Entry::new(SERVICO, CONTA)
            .and_then(|e| e.delete_credential())
            .map_err(falha)
    }
}
