//! Atualização automática do PDV. O servidor central (painel do ClickFinanças) publica o instalador de cada versão com a
//! assinatura Ed25519 do SHA-256 do arquivo. O PDV consulta, baixa, confere o SHA-256 e a assinatura contra a chave
//! pública embutida na compilação, e só então instala. Sem chave embutida (compilação de produção sem
//! `PDV_UPDATE_PUBLIC_KEY`) a atualização fica desligada: nunca se instala o que não dá para verificar.

use std::{
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use reqwest::{Client, StatusCode, redirect::Policy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    banco::Banco,
    erro::{Erro, Resultado},
};

/// Chave pública (base64) de quem assina as atualizações. Em desenvolvimento vale a chave de teste do servidor local.
const CHAVE_PUBLICA: Option<&str> = match option_env!("PDV_UPDATE_PUBLIC_KEY") {
    Some(chave) => Some(chave),
    None if cfg!(debug_assertions) => Some("b9gwDoTopbpRYlPge6BTI7O6Vsc0eErmq/FIijunXtw="),
    None => None,
};
/// Endereço do painel central (sem tenant). Pode ser trocado no banco local (chave `atualizacao_url`) pelo suporte.
const URL_PADRAO: &str = match option_env!("PDV_UPDATE_URL") {
    Some(url) => url,
    None => "http://localhost:8000",
};
const CHAVE_DA_URL: &str = "atualizacao_url";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Oferta {
    pub versao: String,
    pub notas: Option<String>,
    pub publicada_em: Option<String>,
    pub url: String,
    pub nome_do_arquivo: String,
    pub tamanho: u64,
    pub sha256: String,
    pub assinatura: String,
    pub obrigatoria: bool,
}

/// O que aconteceu depois de instalar.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "resultado", rename_all = "snake_case")]
pub enum Instalacao {
    /// O instalador está rodando (ou o arquivo foi trocado) e o PDV vai fechar e reabrir sozinho.
    Reiniciando,
    /// O sistema não permite instalar em silêncio: o instalador foi aberto/baixado e o operador conclui.
    Manual { arquivo: String },
}

pub fn plataforma() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "windows-x86_64",
        ("linux", "x86_64") => "linux-x86_64",
        ("macos", "aarch64") => "darwin-aarch64",
        ("macos", "x86_64") => "darwin-x86_64",
        _ => "desconhecida",
    }
}

pub fn url_do_painel(banco: &Banco) -> Resultado<String> {
    let url = banco.ler::<String>(CHAVE_DA_URL)?.unwrap_or_else(|| URL_PADRAO.to_string());
    Ok(url.trim().trim_end_matches('/').to_string())
}

/// Compara `1.2.3` com `1.2.10` por número (não por texto). Versão fora do formato vira `None`.
pub fn partes_da_versao(versao: &str) -> Option<[u64; 3]> {
    let mut partes = versao.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u64>().ok());
    let versao = [partes.next()??, partes.next()??, partes.next()??];
    partes.next().is_none().then_some(versao)
}

pub fn e_mais_nova(oferecida: &str, atual: &str) -> bool {
    matches!((partes_da_versao(oferecida), partes_da_versao(atual)), (Some(a), Some(b)) if a > b)
}

fn cliente() -> Resultado<Client> {
    Client::builder()
        // O instalador pode ser grande: o prazo é do download inteiro; a consulta usa o próprio prazo curto.
        .timeout(Duration::from_secs(600))
        .connect_timeout(Duration::from_secs(10))
        .redirect(Policy::none())
        .user_agent(concat!("ClickFinancasPDV/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| Erro::novo("rede", format!("Não foi possível preparar a conexão: {e}")))
}

fn sem_conexao(e: reqwest::Error) -> Erro {
    Erro::novo("sem_conexao", format!("Não foi possível falar com o servidor de atualizações: {e}"))
}

/// Pergunta ao painel se há versão mais nova. `None`: está em dia (ou a atualização está desligada nesta compilação).
pub async fn verificar(base: &str, versao_atual: &str) -> Resultado<Option<Oferta>> {
    if CHAVE_PUBLICA.is_none() || plataforma() == "desconhecida" {
        return Ok(None);
    }
    let resposta = cliente()?
        // A versão vem do próprio aplicativo (só números e pontos): não precisa de codificação.
        .get(format!("{base}/pdv-atualizacao/{}?versao={versao_atual}", plataforma()))
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(sem_conexao)?;
    match resposta.status() {
        StatusCode::NO_CONTENT => Ok(None),
        StatusCode::OK => {
            let oferta: Oferta = resposta
                .json()
                .await
                .map_err(|e| Erro::novo("atualizacao_invalida", format!("O servidor de atualizações respondeu algo inesperado: {e}")))?;
            Ok(e_mais_nova(&oferta.versao, versao_atual).then_some(oferta))
        }
        status => Err(Erro::novo("atualizacao_indisponivel", format!("O servidor de atualizações respondeu {status}."))),
    }
}

/// Confere a assinatura Ed25519 do SHA-256 (em hexadecimal) com a chave pública informada (base64).
pub fn assinatura_confere(chave_publica: &str, sha256_hex: &str, assinatura_base64: &str) -> bool {
    let (Ok(chave), Ok(assinatura), Some(digest)) = (STANDARD.decode(chave_publica), STANDARD.decode(assinatura_base64), decodificar_hex(sha256_hex)) else {
        return false;
    };
    let Ok(chave) = <[u8; 32]>::try_from(chave.as_slice()) else {
        return false;
    };
    let (Ok(chave), Ok(assinatura)) = (VerifyingKey::from_bytes(&chave), Signature::from_slice(&assinatura)) else {
        return false;
    };
    chave.verify(&digest, &assinatura).is_ok()
}

fn decodificar_hex(texto: &str) -> Option<Vec<u8>> {
    if texto.len() != 64 || !texto.is_ascii() {
        return None;
    }
    (0..32).map(|i| u8::from_str_radix(&texto[i * 2..i * 2 + 2], 16).ok()).collect()
}

fn em_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Baixa o instalador para `pasta`, confere tamanho, SHA-256 e assinatura e devolve o caminho. Em qualquer falha o
/// arquivo parcial é apagado.
pub async fn baixar(base: &str, oferta: &Oferta, pasta: &Path) -> Resultado<PathBuf> {
    let chave = CHAVE_PUBLICA.ok_or_else(|| Erro::novo("atualizacao_desligada", "Esta versão do PDV não tem a chave de atualização."))?;
    // A assinatura já protege o conteúdo; exigir o mesmo servidor evita também baixar de um endereço qualquer.
    if !oferta.url.starts_with(&format!("{base}/")) {
        return Err(Erro::novo("atualizacao_invalida", "O endereço do instalador não é do servidor de atualizações."));
    }
    if !assinatura_confere(chave, &oferta.sha256, &oferta.assinatura) {
        return Err(Erro::novo("assinatura_invalida", "A assinatura da atualização não confere. Ela não será instalada."));
    }

    std::fs::create_dir_all(pasta).map_err(|e| Erro::novo("disco", format!("Não consegui criar a pasta das atualizações: {e}")))?;
    let nome: String = oferta.nome_do_arquivo.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).collect();
    let destino = pasta.join(&nome);

    let resultado = baixar_para(&oferta.url, oferta, &destino).await;
    if resultado.is_err() {
        let _ = std::fs::remove_file(&destino);
    }
    resultado.map(|_| destino)
}

async fn baixar_para(url: &str, oferta: &Oferta, destino: &Path) -> Resultado<()> {
    let mut resposta = cliente()?.get(url).send().await.map_err(sem_conexao)?;
    if !resposta.status().is_success() {
        return Err(Erro::novo("atualizacao_indisponivel", format!("O servidor não entregou o instalador ({}).", resposta.status())));
    }
    let disco = |e: std::io::Error| Erro::novo("disco", format!("Não consegui gravar o instalador: {e}"));
    let mut arquivo = std::fs::File::create(destino).map_err(disco)?;
    let mut hash = Sha256::new();
    let mut total: u64 = 0;
    while let Some(bloco) = resposta.chunk().await.map_err(sem_conexao)? {
        total += bloco.len() as u64;
        if total > oferta.tamanho {
            return Err(Erro::novo("atualizacao_invalida", "O instalador veio maior que o anunciado."));
        }
        hash.update(&bloco);
        arquivo.write_all(&bloco).map_err(disco)?;
    }
    arquivo.flush().map_err(disco)?;
    if total != oferta.tamanho {
        return Err(Erro::novo("download_incompleto", "O download do instalador terminou antes do fim. Tente de novo."));
    }
    if !em_hex(&hash.finalize()).eq_ignore_ascii_case(&oferta.sha256) {
        return Err(Erro::novo("assinatura_invalida", "O instalador baixado não é o que foi assinado. Ele não será instalado."));
    }
    Ok(())
}

/// Instala o arquivo já conferido. Quando devolve `Reiniciando`, quem chamou deve fechar o aplicativo.
pub fn instalar(arquivo: &Path) -> Resultado<Instalacao> {
    let nome = arquivo.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_lowercase();
    let falha = |e: std::io::Error| Erro::novo("instalacao_falhou", format!("Não consegui iniciar a instalação: {e}"));
    let manual = || {
        let _ = open::that_detached(arquivo);
        Ok(Instalacao::Manual { arquivo: arquivo.display().to_string() })
    };

    if cfg!(windows) {
        let mut comando = if nome.ends_with(".msi") {
            let mut c = std::process::Command::new("msiexec");
            c.args(["/i"]).arg(arquivo).args(["/qb", "/norestart"]);
            c
        } else if nome.ends_with(".exe") {
            let mut c = std::process::Command::new(arquivo);
            c.args(["/S", "/UPDATE"]);
            c
        } else {
            return manual();
        };
        comando.spawn().map_err(falha)?;
        return Ok(Instalacao::Reiniciando);
    }

    if cfg!(target_os = "linux") && nome.ends_with(".appimage") {
        // Só dá para trocar o executável quando o PDV roda de um AppImage; fora disso (pacote .deb, desenvolvimento) fica manual.
        if let Some(atual) = std::env::var_os("APPIMAGE").map(PathBuf::from) {
            use std::os::unix::fs::PermissionsExt;
            let novo = atual.with_extension("novo");
            std::fs::copy(arquivo, &novo).map_err(falha)?;
            std::fs::set_permissions(&novo, std::fs::Permissions::from_mode(0o755)).map_err(falha)?;
            std::fs::rename(&novo, &atual).map_err(falha)?;
            std::process::Command::new(&atual).spawn().map_err(falha)?;
            return Ok(Instalacao::Reiniciando);
        }
    }
    manual()
}

#[cfg(test)]
mod testes {
    use std::{
        io::Read,
        net::TcpListener,
        thread,
    };

    use ed25519_dalek::{Signer, SigningKey};
    use tauri::async_runtime::block_on;

    use super::*;

    #[test]
    fn compara_versoes_por_numero() {
        assert!(e_mais_nova("0.10.0", "0.9.9"));
        assert!(e_mais_nova("1.0.0", "0.99.99"));
        assert!(!e_mais_nova("0.2.0", "0.2.0"));
        assert!(!e_mais_nova("0.1.9", "0.2.0"));
        assert!(!e_mais_nova("lixo", "0.2.0"));
        assert!(!e_mais_nova("0.2", "0.1.0"));
        assert_eq!(partes_da_versao("v1.2.3"), Some([1, 2, 3]));
        assert_eq!(partes_da_versao("1.2.3.4"), None);
    }

    fn chaves() -> (SigningKey, String) {
        let semente = [7u8; 32];
        let chave = SigningKey::from_bytes(&semente);
        let publica = STANDARD.encode(chave.verifying_key().to_bytes());
        (chave, publica)
    }

    fn assinar(chave: &SigningKey, conteudo: &[u8]) -> (String, String) {
        let digest = Sha256::digest(conteudo);
        (em_hex(&digest), STANDARD.encode(chave.sign(&digest).to_bytes()))
    }

    #[test]
    fn so_aceita_assinatura_da_chave_certa_sobre_o_mesmo_hash() {
        let (chave, publica) = chaves();
        let (hash, assinatura) = assinar(&chave, b"instalador");
        assert!(assinatura_confere(&publica, &hash, &assinatura));
        // Outro arquivo, outra chave, lixo: nada passa.
        let (outro_hash, _) = assinar(&chave, b"adulterado");
        assert!(!assinatura_confere(&publica, &outro_hash, &assinatura));
        let outra = STANDARD.encode(SigningKey::from_bytes(&[9u8; 32]).verifying_key().to_bytes());
        assert!(!assinatura_confere(&outra, &hash, &assinatura));
        assert!(!assinatura_confere(&publica, "xyz", &assinatura));
        assert!(!assinatura_confere(&publica, &hash, "não é base64"));
    }

    /// Servidor de uma resposta por conexão: devolve o corpo dado para cada caminho.
    fn servidor(rotas: Vec<(&'static str, u16, Vec<u8>)>) -> String {
        let escuta = TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = format!("http://{}", escuta.local_addr().unwrap());
        thread::spawn(move || {
            for conexao in escuta.incoming() {
                let Ok(mut conexao) = conexao else { return };
                let mut pedido = [0u8; 2048];
                let n = conexao.read(&mut pedido).unwrap_or(0);
                let linha = String::from_utf8_lossy(&pedido[..n]).lines().next().unwrap_or_default().to_string();
                let caminho = linha.split_whitespace().nth(1).unwrap_or_default().to_string();
                let (status, corpo) = rotas
                    .iter()
                    .find(|(prefixo, ..)| caminho.starts_with(prefixo))
                    .map(|(_, s, c)| (*s, c.clone()))
                    .unwrap_or((404, Vec::new()));
                let cabecalho = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corpo.len());
                let _ = conexao.write_all(cabecalho.as_bytes());
                let _ = conexao.write_all(&corpo);
            }
        });
        endereco
    }

    fn oferta(base: &str, versao: &str, conteudo: &[u8], chave: &SigningKey) -> Oferta {
        let (sha256, assinatura) = assinar(chave, conteudo);
        Oferta {
            versao: versao.into(),
            notas: Some("Novidades".into()),
            publicada_em: None,
            url: format!("{base}/pdv-atualizacao/arquivo/1"),
            nome_do_arquivo: "pdv setup.AppImage".into(),
            tamanho: conteudo.len() as u64,
            sha256,
            assinatura,
            obrigatoria: false,
        }
    }

    #[test]
    fn consulta_devolve_a_oferta_ou_nada() {
        // A consulta só roda onde há chave e plataforma conhecida (Linux/Windows/macOS 64 bits em desenvolvimento).
        if CHAVE_PUBLICA.is_none() || plataforma() == "desconhecida" {
            return;
        }
        let (chave, _) = chaves();
        let corpo = serde_json::to_vec(&oferta("http://x", "0.9.0", b"abc", &chave)).unwrap();
        let base = servidor(vec![("/pdv-atualizacao/", 200, corpo)]);
        let achada = block_on(verificar(&base, "0.1.0")).unwrap().expect("há versão nova");
        assert_eq!(achada.versao, "0.9.0");
        // O servidor respondeu uma versão que não é mais nova que a atual: ignora.
        assert_eq!(block_on(verificar(&base, "0.9.0")).unwrap(), None);

        let em_dia = servidor(vec![("/pdv-atualizacao/", 204, Vec::new())]);
        assert_eq!(block_on(verificar(&em_dia, "0.1.0")).unwrap(), None);
        let quebrado = servidor(vec![("/pdv-atualizacao/", 500, Vec::new())]);
        assert_eq!(block_on(verificar(&quebrado, "0.1.0")).unwrap_err().codigo, "atualizacao_indisponivel");
    }

    #[test]
    fn baixa_confere_e_recusa_o_que_nao_foi_assinado() {
        if CHAVE_PUBLICA.is_none() {
            return;
        }
        // A chave de teste não é a de desenvolvimento embutida: só dá para testar o caminho de recusa e de erros de rede.
        let (chave, _) = chaves();
        let conteudo = b"conteudo do instalador".to_vec();
        let base = servidor(vec![("/pdv-atualizacao/arquivo/", 200, conteudo.clone())]);
        let pasta = std::env::temp_dir().join(format!("pdv-atualizacao-teste-{}", std::process::id()));
        let boa = oferta(&base, "0.9.0", &conteudo, &chave);

        // Assinada por quem não é o dono da chave embutida: recusa antes de baixar qualquer coisa.
        assert_eq!(block_on(baixar(&base, &boa, &pasta)).unwrap_err().codigo, "assinatura_invalida");
        assert!(!pasta.exists() || std::fs::read_dir(&pasta).unwrap().next().is_none());

        // Endereço de outro servidor.
        let mut estranha = boa.clone();
        estranha.url = "http://outro.exemplo/arquivo".into();
        assert_eq!(block_on(baixar(&base, &estranha, &pasta)).unwrap_err().codigo, "atualizacao_invalida");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn baixar_para_confere_tamanho_e_hash() {
        let (chave, _) = chaves();
        let conteudo = b"conteudo do instalador".to_vec();
        let pasta = std::env::temp_dir().join(format!("pdv-atualizacao-hash-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let destino = pasta.join("a.bin");

        let base = servidor(vec![("/pdv-atualizacao/arquivo/", 200, conteudo.clone())]);
        let boa = oferta(&base, "0.9.0", &conteudo, &chave);
        block_on(baixar_para(&boa.url, &boa, &destino)).unwrap();
        assert_eq!(std::fs::read(&destino).unwrap(), conteudo);

        // Adulterado no caminho: mesmo tamanho, conteúdo diferente.
        let adulterado = servidor(vec![("/pdv-atualizacao/arquivo/", 200, b"conteudo do instalaDOR".to_vec())]);
        let erro = block_on(baixar_para(&format!("{adulterado}/pdv-atualizacao/arquivo/1"), &boa, &destino)).unwrap_err();
        assert_eq!(erro.codigo, "assinatura_invalida");
        // Cortado: menos bytes que o anunciado.
        let curto = servidor(vec![("/pdv-atualizacao/arquivo/", 200, b"conteudo".to_vec())]);
        assert_eq!(block_on(baixar_para(&format!("{curto}/pdv-atualizacao/arquivo/1"), &boa, &destino)).unwrap_err().codigo, "download_incompleto");
        // Maior que o anunciado.
        let grande = servidor(vec![("/pdv-atualizacao/arquivo/", 200, vec![0u8; 500])]);
        assert_eq!(block_on(baixar_para(&format!("{grande}/pdv-atualizacao/arquivo/1"), &boa, &destino)).unwrap_err().codigo, "atualizacao_invalida");
        // Servidor com erro.
        let falho = servidor(vec![("/pdv-atualizacao/arquivo/", 404, Vec::new())]);
        assert_eq!(block_on(baixar_para(&format!("{falho}/pdv-atualizacao/arquivo/1"), &boa, &destino)).unwrap_err().codigo, "atualizacao_indisponivel");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn url_do_painel_vem_do_banco_quando_o_suporte_troca() {
        let banco = Banco::em_memoria().unwrap();
        assert_eq!(url_do_painel(&banco).unwrap(), URL_PADRAO);
        banco.gravar(CHAVE_DA_URL, &"https://painel.exemplo.com.br/".to_string()).unwrap();
        assert_eq!(url_do_painel(&banco).unwrap(), "https://painel.exemplo.com.br");
    }

    /// Contra o painel local (localhost:8000) com a versão 99.0.0 publicada pelo comando `pdv:publicar-versao`.
    /// Rodar: PDV_UPDATE_URL_TESTE=http://localhost:8000 cargo test --offline servidor_real_atualiza -- --ignored
    #[test]
    #[ignore = "precisa do servidor local com a versão 99.0.0 publicada"]
    fn servidor_real_atualiza() {
        let base = std::env::var("PDV_UPDATE_URL_TESTE").unwrap_or_else(|_| "http://localhost:8000".into());
        let oferta = block_on(verificar(&base, "0.1.0")).unwrap().expect("há versão publicada");
        let pasta = std::env::temp_dir().join(format!("pdv-atualizacao-real-{}", std::process::id()));
        let arquivo = block_on(baixar(&base, &oferta, &pasta)).unwrap();
        assert_eq!(std::fs::metadata(&arquivo).unwrap().len(), oferta.tamanho);
        println!("baixado e conferido: {} ({} bytes, versão {})", arquivo.display(), oferta.tamanho, oferta.versao);
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
