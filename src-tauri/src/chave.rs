use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use serde::Deserialize;

use crate::erro::{Erro, Resultado};

const PREFIXO: &str = "CFPDV1.";

/// Conteúdo da chave de liberação copiada do painel (Configurações > PDV).
#[derive(Debug, Deserialize)]
pub struct ChaveDeLiberacao {
    pub url: String,
    pub codigo: String,
}

fn invalida() -> Erro {
    Erro::novo(
        "chave_invalida",
        "Chave inválida. Copie a chave inteira no painel e cole aqui.",
    )
}

/// `permitir_http` vale apenas em desenvolvimento.
pub fn ler(texto: &str, permitir_http: bool) -> Resultado<ChaveDeLiberacao> {
    let limpo: String = texto.chars().filter(|c| !c.is_whitespace()).collect();
    let corpo = limpo.strip_prefix(PREFIXO).ok_or_else(invalida)?;
    let bytes = URL_SAFE_NO_PAD.decode(corpo).map_err(|_| invalida())?;
    let mut chave: ChaveDeLiberacao = serde_json::from_slice(&bytes).map_err(|_| invalida())?;

    let url = Url::parse(&chave.url).map_err(|_| invalida())?;
    match url.scheme() {
        "https" => {}
        "http" if permitir_http => {}
        _ => {
            return Err(Erro::novo(
                "endereco_inseguro",
                "O endereço da chave precisa usar HTTPS.",
            ));
        }
    }
    if url.host_str().is_none() || chave.codigo.trim().is_empty() {
        return Err(invalida());
    }
    chave.url = chave.url.trim_end_matches('/').to_string();

    Ok(chave)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn montar(json: &str) -> String {
        format!("{PREFIXO}{}", URL_SAFE_NO_PAD.encode(json))
    }

    #[test]
    fn le_a_chave_ignorando_espacos_e_quebras_de_linha() {
        let mut texto = montar(r#"{"url":"https://loja.exemplo.com.br/","codigo":"K7QF-3MZP"}"#);
        texto.insert_str(12, " \n");
        let chave = ler(&format!("  {texto}\n"), false).unwrap();

        assert_eq!(chave.url, "https://loja.exemplo.com.br");
        assert_eq!(chave.codigo, "K7QF-3MZP");
    }

    #[test]
    fn recusa_prefixo_errado_e_conteudo_quebrado() {
        for texto in ["", "abc", "CFPDV2.eyJ9", "CFPDV1.%%%", "CFPDV1.eyJ9"] {
            assert_eq!(
                ler(texto, true).unwrap_err().codigo,
                "chave_invalida",
                "{texto}"
            );
        }
    }

    #[test]
    fn exige_https_fora_do_desenvolvimento() {
        let texto = montar(r#"{"url":"http://dev.localhost:8000","codigo":"K7QF-3MZP"}"#);

        assert_eq!(ler(&texto, false).unwrap_err().codigo, "endereco_inseguro");
        assert!(ler(&texto, true).is_ok());
    }
}
