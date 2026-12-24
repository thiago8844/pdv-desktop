//! Impressora térmica ESC/POS e gaveta de dinheiro. A gaveta (conector RJ11) fica ligada à impressora e abre por um
//! pulso enviado por ela, então o mesmo caminho serve para os dois.
//!
//! O PDV não precisa rodar no mesmo computador que a impressora, nem no Windows. Meios de conexão:
//! - `Rede`: impressora com porta de rede, TCP direto (porta 9100). Funciona em qualquer sistema.
//! - `Compartilhada`: impressora ligada a um PC Windows e compartilhada (`\\PC\NOME`). No Windows usa `copy /B`; fora dele,
//!   `smbclient` (pacote do sistema) com o usuário do PC, se houver.
//! - `Cups`: fila do CUPS (Linux e macOS) enviada em modo cru, útil quando o sistema já enxerga a impressora.
//! - `Dispositivo`: arquivo do dispositivo (`/dev/usb/lp0`, `/dev/ttyUSB0`, `COM3`).
//!
//! Os dados são enviados em modo cru: o PDV monta o ESC/POS, sem driver do fabricante.

use std::{
    io::Write,
    net::{TcpStream, ToSocketAddrs},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use crate::{
    banco::Banco,
    erro::{Erro, Resultado},
};

const CHAVE: &str = "configuracao_impressora";
const SERVICO_DO_COFRE: &str = "br.com.clickfinancas.pdv";
const CONTA_DA_SENHA: &str = "impressora-compartilhada";
const ESPERA: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Conexao {
    #[default]
    Nenhuma,
    Rede {
        endereco: String,
        porta: u16,
    },
    Compartilhada {
        /// Nome ou IP do PC onde a impressora está ligada.
        servidor: String,
        /// Nome do compartilhamento da impressora.
        nome: String,
        /// Vazio: usa o acesso de convidado (ou o usuário já logado, no Windows). A senha fica no cofre do sistema.
        usuario: Option<String>,
    },
    Cups {
        fila: String,
    },
    /// Impressora instalada neste computador, em modo cru (sem diálogo, sem driver gráfico).
    /// `nome` vazio: a impressora padrão do sistema, seja qual for no momento.
    Sistema {
        nome: Option<String>,
    },
    Dispositivo {
        caminho: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum QuandoAbrirAGaveta {
    Nunca,
    /// Quando a venda tem pagamento em dinheiro.
    #[default]
    Dinheiro,
    Sempre,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfiguracaoImpressora {
    pub conexao: Conexao,
    /// Caracteres por linha: 32 (58 mm), 42 ou 48 (80 mm).
    pub colunas: u8,
    pub cortar: bool,
    pub abrir_gaveta: QuandoAbrirAGaveta,
    /// Pino do conector da gaveta: 0 (pino 2) ou 1 (pino 5).
    pub pino_da_gaveta: u8,
    /// Número da página de códigos PC850 na impressora (`ESC t n`). Quase todas usam 2; algumas, 3.
    pub pagina_de_codigos: u8,
    /// Só devolvido nas leituras: a senha do compartilhamento está no cofre.
    #[serde(default)]
    pub tem_senha: bool,
}

impl Default for ConfiguracaoImpressora {
    fn default() -> Self {
        Self {
            conexao: Conexao::Nenhuma,
            colunas: 48,
            cortar: true,
            abrir_gaveta: QuandoAbrirAGaveta::default(),
            pino_da_gaveta: 0,
            pagina_de_codigos: 2,
            tem_senha: false,
        }
    }
}

impl ConfiguracaoImpressora {
    pub fn configurada(&self) -> bool {
        self.conexao != Conexao::Nenhuma
    }

    pub fn validar(&self) -> Resultado<()> {
        let recusa = |mensagem: &str| Err(Erro::novo("impressora_invalida", mensagem));
        if !(24..=64).contains(&self.colunas) {
            return recusa("Use de 24 a 64 colunas (32 para 58 mm, 48 para 80 mm).");
        }
        if self.pino_da_gaveta > 1 {
            return recusa("O pino da gaveta é 0 (pino 2) ou 1 (pino 5).");
        }
        match &self.conexao {
            Conexao::Nenhuma => {}
            Conexao::Rede { endereco, porta } => {
                if endereco.trim().is_empty() {
                    return recusa("Informe o endereço (IP ou nome) da impressora.");
                }
                if *porta == 0 {
                    return recusa("Informe a porta da impressora (normalmente 9100).");
                }
            }
            Conexao::Compartilhada { servidor, nome, .. } => {
                if servidor.trim().is_empty() || nome.trim().is_empty() {
                    return recusa("Informe o computador e o nome do compartilhamento da impressora.");
                }
                if [servidor, nome].iter().any(|texto| texto.contains(['/', '\\', '"'])) {
                    return recusa("O computador e o compartilhamento não levam barras nem aspas: use só o nome, como em PC-CAIXA e EPSON.");
                }
            }
            Conexao::Cups { fila } => {
                if fila.trim().is_empty() {
                    return recusa("Informe o nome da fila de impressão do CUPS.");
                }
            }
            Conexao::Sistema { .. } => {}
            Conexao::Dispositivo { caminho } => {
                if caminho.trim().is_empty() {
                    return recusa("Informe o dispositivo da impressora (por exemplo /dev/usb/lp0 ou COM3).");
                }
            }
        }
        Ok(())
    }
}

pub fn ler(banco: &Banco) -> Resultado<ConfiguracaoImpressora> {
    let mut configuracao = banco.ler::<ConfiguracaoImpressora>(CHAVE)?.unwrap_or_default();
    configuracao.tem_senha = senha_guardada().is_some();
    Ok(configuracao)
}

/// Grava a configuração. `senha`: `None` mantém a atual; texto vazio apaga; outro texto substitui.
pub fn salvar(banco: &Banco, configuracao: &ConfiguracaoImpressora, senha: Option<&str>) -> Resultado<()> {
    configuracao.validar()?;
    if let Some(senha) = senha {
        let entrada = keyring::Entry::new(SERVICO_DO_COFRE, CONTA_DA_SENHA).map_err(falha_do_cofre)?;
        if senha.is_empty() {
            let _ = entrada.delete_credential();
        } else {
            entrada.set_password(senha).map_err(falha_do_cofre)?;
        }
    }
    let mut guardada = configuracao.clone();
    guardada.tem_senha = false;
    banco.gravar(CHAVE, &guardada)
}

fn falha_do_cofre(erro: keyring::Error) -> Erro {
    Erro::novo("cofre_indisponivel", format!("Não foi possível usar o cofre de senhas do sistema: {erro}"))
}

fn senha_guardada() -> Option<String> {
    keyring::Entry::new(SERVICO_DO_COFRE, CONTA_DA_SENHA).ok()?.get_password().ok()
}

// --- ESC/POS

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Alinhamento {
    #[default]
    Esquerda,
    Centro,
    Direita,
}

/// Uma linha para imprimir. A divisão em colunas (valores à direita, por exemplo) já vem pronta no texto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Linha {
    pub texto: String,
    #[serde(default)]
    pub alinhamento: Alinhamento,
    #[serde(default)]
    pub negrito: bool,
    /// Letra com o dobro da largura e da altura.
    #[serde(default)]
    pub grande: bool,
}

/// Página de códigos PC850 a partir do byte 0x80.
const PC850: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{AD}±‗¾¶§÷¸°¨·¹³²■\u{A0}";

/// Texto em PC850. O que a página não tem vira `?`; quebras de linha e tabulações viram espaço (a linha é inteira).
pub fn codificar(texto: &str) -> Vec<u8> {
    texto
        .chars()
        .map(|letra| match letra {
            '\u{20}'..='\u{7E}' => letra as u8,
            '\t' | '\n' | '\r' => b' ',
            outra => PC850.chars().position(|c| c == outra).map_or(b'?', |indice| 0x80 + indice as u8),
        })
        .collect()
}

const ESC: u8 = 0x1B;
const GS: u8 = 0x1D;

/// Pulso para abrir a gaveta: `ESC p pino 25 250` (50 ms ligado, 500 ms desligado).
pub fn pulso_da_gaveta(pino: u8) -> [u8; 5] {
    [ESC, b'p', pino.min(1), 25, 250]
}

/// Documento pronto para enviar: inicialização, página de códigos, linhas e corte.
pub fn montar(linhas: &[Linha], configuracao: &ConfiguracaoImpressora) -> Vec<u8> {
    let mut bytes = vec![ESC, b'@', ESC, b't', configuracao.pagina_de_codigos];
    for linha in linhas {
        bytes.extend([ESC, b'a', match linha.alinhamento {
            Alinhamento::Esquerda => 0,
            Alinhamento::Centro => 1,
            Alinhamento::Direita => 2,
        }]);
        bytes.extend([ESC, b'E', u8::from(linha.negrito)]);
        bytes.extend([GS, b'!', if linha.grande { 0x11 } else { 0x00 }]);
        bytes.extend(codificar(&linha.texto));
        bytes.push(b'\n');
    }
    // Volta ao normal para o que vier depois.
    bytes.extend([ESC, b'a', 0, ESC, b'E', 0, GS, b'!', 0]);
    if configuracao.cortar {
        // Avança o papel até a lâmina e corta parcialmente.
        bytes.extend([GS, b'V', 66, 3]);
    } else {
        bytes.extend(b"\n\n\n");
    }
    bytes
}

/// Só o pulso da gaveta, com a impressora inicializada.
pub fn montar_gaveta(configuracao: &ConfiguracaoImpressora) -> Vec<u8> {
    let mut bytes = vec![ESC, b'@'];
    bytes.extend(pulso_da_gaveta(configuracao.pino_da_gaveta));
    bytes
}

/// Página de teste com acentos, para conferir a página de códigos e a largura.
pub fn pagina_de_teste(configuracao: &ConfiguracaoImpressora) -> Vec<Linha> {
    let largura = configuracao.colunas as usize;
    let normal = |texto: &str| Linha { texto: texto.to_string(), ..Linha::default() };
    vec![
        Linha { texto: "TESTE DE IMPRESSÃO".into(), alinhamento: Alinhamento::Centro, negrito: true, grande: true },
        Linha { texto: "ClickFinanças PDV".into(), alinhamento: Alinhamento::Centro, ..Linha::default() },
        normal(&"-".repeat(largura)),
        normal("Acentos: áéíóú âêô ãõ ç ÁÉÍÓÚ ÃÕ Ç"),
        normal("Símbolos: º ª ° ± × ÷ ¢ £ ½ ¼ § ¿"),
        normal(&format!("Colunas: {largura}")),
        normal(&"0123456789".repeat(largura / 10 + 1)[..largura]),
        normal(&"-".repeat(largura)),
        Linha { texto: "Se leu tudo certo, está pronta.".into(), alinhamento: Alinhamento::Centro, ..Linha::default() },
    ]
}

// --- Envio

/// Envia os bytes pelo meio configurado.
pub fn enviar(configuracao: &ConfiguracaoImpressora, bytes: &[u8]) -> Resultado<()> {
    match &configuracao.conexao {
        Conexao::Nenhuma => Err(Erro::novo(
            "impressora_nao_configurada",
            "Nenhuma impressora configurada. O gerente configura em Configurações > Impressora térmica.",
        )),
        Conexao::Rede { endereco, porta } => enviar_pela_rede(endereco.trim(), *porta, bytes),
        Conexao::Dispositivo { caminho } => enviar_ao_dispositivo(caminho.trim(), bytes),
        Conexao::Cups { fila } => enviar_ao_cups(fila.trim(), bytes),
        Conexao::Sistema { nome } => enviar_ao_sistema(nome.as_deref().map(str::trim).filter(|n| !n.is_empty()), bytes),
        Conexao::Compartilhada { servidor, nome, usuario } => {
            enviar_ao_compartilhamento(servidor.trim(), nome.trim(), usuario.as_deref().map(str::trim).filter(|u| !u.is_empty()), bytes)
        }
    }
}

fn falha(detalhe: impl std::fmt::Display) -> Erro {
    Erro::novo("impressora_falhou", format!("Não foi possível imprimir: {detalhe}"))
}

fn enviar_pela_rede(endereco: &str, porta: u16, bytes: &[u8]) -> Resultado<()> {
    let destino = (endereco, porta)
        .to_socket_addrs()
        .map_err(|e| falha(format!("não achei a impressora em {endereco} ({e}). Confira o endereço.")))?
        .next()
        .ok_or_else(|| falha(format!("o endereço {endereco} não existe.")))?;
    let mut conexao = TcpStream::connect_timeout(&destino, Duration::from_secs(4))
        .map_err(|e| falha(format!("a impressora em {endereco}:{porta} não respondeu ({e}). Confira se está ligada e na mesma rede.")))?;
    conexao.set_write_timeout(Some(ESPERA)).ok();
    conexao.write_all(bytes).and_then(|_| conexao.flush()).map_err(|e| falha(format!("a conexão com a impressora caiu ({e}).")))
}

fn enviar_ao_dispositivo(caminho: &str, bytes: &[u8]) -> Resultado<()> {
    // No Windows, portas acima de COM9 só abrem com o prefixo de dispositivo.
    let caminho = if cfg!(windows) && caminho.to_ascii_uppercase().starts_with("COM") { format!(r"\\.\{caminho}") } else { caminho.to_string() };
    let mut arquivo = std::fs::OpenOptions::new().write(true).open(&caminho).map_err(|e| {
        let dica = if e.kind() == std::io::ErrorKind::PermissionDenied && cfg!(unix) {
            " No Linux, o usuário precisa estar no grupo `lp` (ou `dialout`, para portas seriais)."
        } else {
            ""
        };
        falha(format!("não consegui abrir {caminho} ({e}).{dica}"))
    })?;
    arquivo.write_all(bytes).and_then(|_| arquivo.flush()).map_err(|e| falha(format!("falha ao escrever em {caminho} ({e}).")))
}

/// Arquivo temporário com os bytes, apagado ao sair.
struct Temporario(std::path::PathBuf);

impl Temporario {
    fn novo(bytes: &[u8]) -> Resultado<Self> {
        let caminho = std::env::temp_dir().join(format!("pdv-impressao-{}-{}.bin", std::process::id(), ulid::Ulid::new()));
        std::fs::write(&caminho, bytes).map_err(|e| falha(format!("não consegui preparar o arquivo de impressão ({e}).")))?;
        Ok(Self(caminho))
    }
}

impl Drop for Temporario {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Programa e argumentos do CUPS para enviar o arquivo em modo cru.
pub fn comando_do_cups(fila: &str, arquivo: &Path) -> (String, Vec<String>) {
    ("lp".into(), vec!["-d".into(), fila.into(), "-o".into(), "raw".into(), arquivo.display().to_string()])
}

fn enviar_ao_cups(fila: &str, bytes: &[u8]) -> Resultado<()> {
    let arquivo = Temporario::novo(bytes)?;
    let (programa, argumentos) = comando_do_cups(fila, &arquivo.0);
    executar(&programa, &argumentos, &[]).map_err(|e| falha(format!("o CUPS recusou a fila \"{fila}\" ({e}).")))
}

/// Programa e argumentos para mandar o arquivo cru a uma impressora instalada. Sem nome, a padrão do sistema.
pub fn comando_do_sistema(nome: Option<&str>, arquivo: &Path) -> (String, Vec<String>) {
    if cfg!(windows) {
        // Escrita direta no spooler (winspool, tipo RAW): não abre diálogo e não passa pelo driver gráfico.
        let script = format!(
            r#"$ErrorActionPreference='Stop'
$nome = {nome}
if (-not $nome) {{ $nome = (Get-CimInstance Win32_Printer | Where-Object {{ $_.Default }} | Select-Object -First 1).Name }}
if (-not $nome) {{ throw 'Nenhuma impressora padrão definida no Windows.' }}
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public class Cru {{
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Ansi)] public class Doc {{ [MarshalAs(UnmanagedType.LPStr)] public string n; [MarshalAs(UnmanagedType.LPStr)] public string o; [MarshalAs(UnmanagedType.LPStr)] public string t; }}
  [DllImport("winspool.Drv", EntryPoint="OpenPrinterA", CharSet=CharSet.Ansi, SetLastError=true)] public static extern bool OpenPrinter(string p, out IntPtr h, IntPtr d);
  [DllImport("winspool.Drv", SetLastError=true)] public static extern bool ClosePrinter(IntPtr h);
  [DllImport("winspool.Drv", EntryPoint="StartDocPrinterA", CharSet=CharSet.Ansi, SetLastError=true)] public static extern bool StartDocPrinter(IntPtr h, int l, [In] Doc d);
  [DllImport("winspool.Drv", SetLastError=true)] public static extern bool EndDocPrinter(IntPtr h);
  [DllImport("winspool.Drv", SetLastError=true)] public static extern bool StartPagePrinter(IntPtr h);
  [DllImport("winspool.Drv", SetLastError=true)] public static extern bool EndPagePrinter(IntPtr h);
  [DllImport("winspool.Drv", SetLastError=true)] public static extern bool WritePrinter(IntPtr h, byte[] b, int c, out int w);
}}
'@
$bytes = [System.IO.File]::ReadAllBytes({arquivo})
$h = [IntPtr]::Zero
if (-not [Cru]::OpenPrinter($nome, [ref]$h, [IntPtr]::Zero)) {{ throw "Não encontrei a impressora '$nome'." }}
$d = New-Object Cru+Doc; $d.n = 'PDV'; $d.t = 'RAW'
[void][Cru]::StartDocPrinter($h, 1, $d); [void][Cru]::StartPagePrinter($h)
$w = 0; $ok = [Cru]::WritePrinter($h, $bytes, $bytes.Length, [ref]$w)
[void][Cru]::EndPagePrinter($h); [void][Cru]::EndDocPrinter($h); [void][Cru]::ClosePrinter($h)
if (-not $ok) {{ throw 'O Windows recusou os dados da impressora.' }}"#,
            nome = nome.map(|n| format!("'{}'", n.replace('\'', "''"))).unwrap_or_else(|| "$null".into()),
            arquivo = format!("'{}'", arquivo.display().to_string().replace('\'', "''")),
        );
        ("powershell".into(), vec!["-NoProfile".into(), "-NonInteractive".into(), "-Command".into(), script])
    } else {
        let mut argumentos = Vec::new();
        if let Some(nome) = nome {
            argumentos.extend(["-d".into(), nome.to_string()]);
        }
        argumentos.extend(["-o".into(), "raw".into(), arquivo.display().to_string()]);
        ("lp".into(), argumentos)
    }
}

fn enviar_ao_sistema(nome: Option<&str>, bytes: &[u8]) -> Resultado<()> {
    let arquivo = Temporario::novo(bytes)?;
    let (programa, argumentos) = comando_do_sistema(nome, &arquivo.0);
    executar(&programa, &argumentos, &[]).map_err(|e| {
        falha(match nome {
            Some(nome) => format!("o sistema recusou a impressora \"{nome}\" ({e})."),
            None => format!("o sistema não conseguiu usar a impressora padrão ({e})."),
        })
    })
}

/// Programa, argumentos e variáveis do envio a um compartilhamento do Windows.
pub fn comando_do_compartilhamento(servidor: &str, nome: &str, usuario: Option<&str>, senha: Option<&str>, arquivo: &Path) -> (String, Vec<String>, Vec<(String, String)>) {
    if cfg!(windows) {
        let destino = format!(r"\\{servidor}\{nome}");
        (
            "cmd".into(),
            vec!["/C".into(), "copy".into(), "/B".into(), arquivo.display().to_string(), destino],
            Vec::new(),
        )
    } else {
        let mut argumentos = vec![format!("//{servidor}/{nome}"), "-c".into(), format!("print \"{}\"", arquivo.display())];
        let mut ambiente = Vec::new();
        match usuario {
            Some(usuario) => {
                argumentos.extend(["-U".into(), usuario.to_string()]);
                // A senha vai por variável de ambiente, não pela linha de comando (que outros usuários enxergam).
                ambiente.push(("PASSWD".into(), senha.unwrap_or_default().to_string()));
            }
            None => argumentos.push("-N".into()),
        }
        ("smbclient".into(), argumentos, ambiente)
    }
}

fn enviar_ao_compartilhamento(servidor: &str, nome: &str, usuario: Option<&str>, bytes: &[u8]) -> Resultado<()> {
    let arquivo = Temporario::novo(bytes)?;
    let senha = senha_guardada();
    if cfg!(windows) {
        if let Some(usuario) = usuario {
            // Entra no PC com o usuário informado antes de copiar; sem isso vale o usuário do Windows.
            let _ = executar(
                "net",
                &["use".into(), format!(r"\\{servidor}\{nome}"), senha.clone().unwrap_or_default(), format!("/user:{usuario}")],
                &[],
            );
        }
    }
    let (programa, argumentos, ambiente) = comando_do_compartilhamento(servidor, nome, usuario, senha.as_deref(), &arquivo.0);
    executar(&programa, &argumentos, &ambiente).map_err(|e| {
        let dica = if cfg!(windows) {
            " Confira o nome do PC e do compartilhamento e se a impressora está compartilhada com permissão para todos ou para este usuário."
        } else {
            " Confira se o `smbclient` está instalado (pacote smbclient), o nome do PC e do compartilhamento, e o usuário e a senha."
        };
        falha(format!("o compartilhamento \\\\{servidor}\\{nome} recusou o envio ({e}).{dica}"))
    })
}

/// Roda um programa esperando no máximo 15 s. O erro leva o que o programa escreveu, para o suporte entender.
fn executar(programa: &str, argumentos: &[String], ambiente: &[(String, String)]) -> Result<(), String> {
    let mut filho = Command::new(programa)
        .args(argumentos)
        .envs(ambiente.iter().map(|(chave, valor)| (chave, valor)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("não consegui executar `{programa}`: {e}"))?;
    let inicio = Instant::now();
    loop {
        match filho.try_wait() {
            Ok(Some(status)) => {
                let saida = filho.wait_with_output().map_err(|e| e.to_string())?;
                if status.success() {
                    return Ok(());
                }
                let texto = format!("{}{}", String::from_utf8_lossy(&saida.stderr), String::from_utf8_lossy(&saida.stdout));
                let texto = texto.trim();
                return Err(if texto.is_empty() { format!("`{programa}` terminou com {status}") } else { texto.chars().take(300).collect() });
            }
            Ok(None) if inicio.elapsed() > ESPERA => {
                let _ = filho.kill();
                return Err(format!("`{programa}` demorou mais de {} s", ESPERA.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// Impressoras que o sistema já conhece (CUPS, ou o spooler do Windows), para ajudar a escolher o nome certo.
pub fn impressoras_do_sistema() -> Vec<ImpressoraDoSistema> {
    let saida = |programa: &str, argumentos: &[&str]| -> Vec<String> {
        Command::new(programa)
            .args(argumentos)
            .output()
            .map(|saida| String::from_utf8_lossy(&saida.stdout).lines().map(|linha| linha.trim().to_string()).filter(|linha| !linha.is_empty()).collect())
            .unwrap_or_default()
    };
    let (nomes, padrao) = if cfg!(windows) {
        (
            saida("powershell", &["-NoProfile", "-Command", "Get-CimInstance Win32_Printer | Select-Object -ExpandProperty Name"]),
            saida("powershell", &["-NoProfile", "-Command", "(Get-CimInstance Win32_Printer | Where-Object { $_.Default }).Name"]).into_iter().next(),
        )
    } else {
        // `lpstat -d` responde "destino padrão do sistema: NOME" (ou, em inglês, "system default destination: NOME").
        let padrao = saida("lpstat", &["-d"]).into_iter().next().and_then(|linha| linha.rsplit_once(": ").map(|(_, nome)| nome.trim().to_string()));
        (saida("lpstat", &["-e"]), padrao)
    };
    nomes.into_iter().map(|nome| ImpressoraDoSistema { padrao: padrao.as_deref() == Some(nome.as_str()), nome }).collect()
}

/// Impressora instalada no computador; `padrao` marca a que o sistema usa quando ninguém escolhe.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ImpressoraDoSistema {
    pub nome: String,
    pub padrao: bool,
}

#[cfg(test)]
mod testes {
    use std::{io::Read, net::TcpListener};

    use super::*;

    fn linha(texto: &str) -> Linha {
        Linha { texto: texto.into(), ..Linha::default() }
    }

    #[test]
    fn pagina_850_tem_128_letras_e_acentos_no_lugar() {
        assert_eq!(PC850.chars().count(), 128);
        assert_eq!(codificar("áéíóú"), [0xA0, 0x82, 0xA1, 0xA2, 0xA3]);
        assert_eq!(codificar("ãõç ÁÃÕÇ"), [0xC6, 0xE4, 0x87, b' ', 0xB5, 0xC7, 0xE5, 0x80]);
        assert_eq!(codificar("R$ 1,50 º"), b"R$ 1,50 \xA7".to_vec());
        // O que a página não tem vira interrogação; quebras de linha viram espaço.
        assert_eq!(codificar("€\nok"), b"? ok".to_vec());
    }

    #[test]
    fn monta_o_documento_com_alinhamento_negrito_e_corte() {
        let configuracao = ConfiguracaoImpressora { colunas: 48, cortar: true, ..Default::default() };
        let bytes = montar(&[Linha { texto: "Olá".into(), alinhamento: Alinhamento::Centro, negrito: true, grande: true }, linha("fim")], &configuracao);
        assert_eq!(&bytes[..5], [0x1B, b'@', 0x1B, b't', 2]);
        let corpo = &bytes[5..];
        assert_eq!(&corpo[..9], [0x1B, b'a', 1, 0x1B, b'E', 1, 0x1D, b'!', 0x11]);
        assert_eq!(&corpo[9..13], [b'O', b'l', 0xA0, b'\n']);
        assert!(bytes.ends_with(&[0x1D, b'V', 66, 3]));

        let sem_corte = montar(&[linha("x")], &ConfiguracaoImpressora { cortar: false, ..Default::default() });
        assert!(sem_corte.ends_with(b"\n\n\n") && !sem_corte.windows(2).any(|par| par == [0x1D, b'V']));
    }

    #[test]
    fn pulso_da_gaveta_usa_o_pino_pedido() {
        assert_eq!(pulso_da_gaveta(0), [0x1B, b'p', 0, 25, 250]);
        assert_eq!(pulso_da_gaveta(1), [0x1B, b'p', 1, 25, 250]);
        assert_eq!(pulso_da_gaveta(9), [0x1B, b'p', 1, 25, 250]);
        let so_gaveta = montar_gaveta(&ConfiguracaoImpressora { pino_da_gaveta: 1, ..Default::default() });
        assert_eq!(so_gaveta, [0x1B, b'@', 0x1B, b'p', 1, 25, 250]);
    }

    #[test]
    fn confere_a_configuracao_de_cada_meio() {
        let com = |conexao| ConfiguracaoImpressora { conexao, ..Default::default() }.validar().map_err(|e| e.codigo);
        assert!(com(Conexao::Nenhuma).is_ok());
        assert!(com(Conexao::Rede { endereco: "192.168.0.50".into(), porta: 9100 }).is_ok());
        assert!(com(Conexao::Rede { endereco: " ".into(), porta: 9100 }).is_err());
        assert!(com(Conexao::Rede { endereco: "x".into(), porta: 0 }).is_err());
        assert!(com(Conexao::Compartilhada { servidor: "PC-CAIXA".into(), nome: "EPSON".into(), usuario: None }).is_ok());
        assert!(com(Conexao::Compartilhada { servidor: r"\\PC-CAIXA".into(), nome: "EPSON".into(), usuario: None }).is_err());
        assert!(com(Conexao::Compartilhada { servidor: "PC".into(), nome: "".into(), usuario: None }).is_err());
        assert!(com(Conexao::Cups { fila: "".into() }).is_err());
        assert!(com(Conexao::Dispositivo { caminho: "".into() }).is_err());
        assert!(ConfiguracaoImpressora { colunas: 10, ..Default::default() }.validar().is_err());
        assert!(ConfiguracaoImpressora { pino_da_gaveta: 2, ..Default::default() }.validar().is_err());
    }

    #[test]
    fn envia_pela_rede_e_explica_quando_nao_acha_a_impressora() {
        let ouvinte = TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        let recebido = std::thread::spawn(move || {
            let (mut conexao, _) = ouvinte.accept().unwrap();
            let mut dados = Vec::new();
            conexao.read_to_end(&mut dados).unwrap();
            dados
        });
        let configuracao = ConfiguracaoImpressora { conexao: Conexao::Rede { endereco: "127.0.0.1".into(), porta }, ..Default::default() };
        let documento = montar(&[linha("Venda ok")], &configuracao);
        enviar(&configuracao, &documento).unwrap();
        assert_eq!(recebido.join().unwrap(), documento);

        // Porta fechada: erro em palavras de balcão.
        let fechada = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let erro = enviar(&ConfiguracaoImpressora { conexao: Conexao::Rede { endereco: "127.0.0.1".into(), porta: fechada }, ..Default::default() }, b"x").unwrap_err();
        assert_eq!(erro.codigo, "impressora_falhou");
        assert!(erro.mensagem.contains("não respondeu"));
    }

    #[test]
    fn envia_ao_dispositivo_e_avisa_quando_nao_existe() {
        let arquivo = std::env::temp_dir().join(format!("pdv-impressora-teste-{}", std::process::id()));
        std::fs::write(&arquivo, b"").unwrap();
        let configuracao = ConfiguracaoImpressora { conexao: Conexao::Dispositivo { caminho: arquivo.display().to_string() }, ..Default::default() };
        enviar(&configuracao, &montar_gaveta(&configuracao)).unwrap();
        assert_eq!(std::fs::read(&arquivo).unwrap(), montar_gaveta(&configuracao));
        std::fs::remove_file(&arquivo).unwrap();

        let erro = enviar(&configuracao, b"x").unwrap_err();
        assert_eq!(erro.codigo, "impressora_falhou");
        assert!(erro.mensagem.contains("não consegui abrir"));
        assert_eq!(enviar(&ConfiguracaoImpressora::default(), b"x").unwrap_err().codigo, "impressora_nao_configurada");
    }

    #[test]
    fn monta_os_comandos_do_cups_e_do_compartilhamento_do_windows() {
        let (programa, argumentos) = comando_do_cups("EPSON_TM", Path::new("/tmp/a.bin"));
        assert_eq!((programa.as_str(), argumentos), ("lp", vec!["-d", "EPSON_TM", "-o", "raw", "/tmp/a.bin"].into_iter().map(String::from).collect()));

        let (programa, argumentos, ambiente) = comando_do_compartilhamento("PC-CAIXA", "EPSON", None, None, Path::new("/tmp/a.bin"));
        if cfg!(windows) {
            assert_eq!(programa, "cmd");
            assert!(argumentos.contains(&r"\\PC-CAIXA\EPSON".to_string()));
        } else {
            assert_eq!(programa, "smbclient");
            assert_eq!(argumentos, ["//PC-CAIXA/EPSON", "-c", "print \"/tmp/a.bin\"", "-N"]);
            assert!(ambiente.is_empty());

            // Com usuário, a senha nunca entra nos argumentos.
            let (_, argumentos, ambiente) = comando_do_compartilhamento("PC-CAIXA", "EPSON", Some("caixa"), Some("segredo"), Path::new("/tmp/a.bin"));
            assert!(argumentos.iter().all(|a| !a.contains("segredo")));
            assert_eq!(argumentos[3..], ["-U", "caixa"]);
            assert_eq!(ambiente, vec![("PASSWD".to_string(), "segredo".to_string())]);
        }
    }

    #[test]
    fn impressora_do_sistema_usa_a_padrao_quando_nao_ha_nome() {
        if cfg!(unix) {
            let arquivo = Path::new("/tmp/x.bin");
            assert_eq!(comando_do_sistema(None, arquivo).1, vec!["-o", "raw", "/tmp/x.bin"]);
            assert_eq!(comando_do_sistema(Some("EPSON"), arquivo).1, vec!["-d", "EPSON", "-o", "raw", "/tmp/x.bin"]);
        }
        let valida = |nome| ConfiguracaoImpressora { conexao: Conexao::Sistema { nome }, ..Default::default() }.validar().is_ok();
        assert!(valida(None));
        assert!(valida(Some("EPSON".into())));
    }

    #[test]
    fn executar_devolve_o_que_o_programa_disse_quando_falha() {
        if cfg!(unix) {
            assert!(executar("true", &[], &[]).is_ok());
            let erro = executar("sh", &["-c".into(), "echo sem permissão >&2; exit 3".into()], &[]).unwrap_err();
            assert!(erro.contains("sem permissão"));
            assert!(executar("programa-que-nao-existe-xyz", &[], &[]).unwrap_err().contains("não consegui executar"));
        }
    }

    #[test]
    fn grava_e_le_a_configuracao_sem_guardar_senha_no_banco() {
        let banco = Banco::em_memoria().unwrap();
        assert_eq!(ler(&banco).unwrap().conexao, Conexao::Nenhuma);

        let configuracao = ConfiguracaoImpressora {
            conexao: Conexao::Compartilhada { servidor: "PC-CAIXA".into(), nome: "EPSON".into(), usuario: Some("caixa".into()) },
            colunas: 42,
            abrir_gaveta: QuandoAbrirAGaveta::Sempre,
            pino_da_gaveta: 1,
            ..Default::default()
        };
        salvar(&banco, &configuracao, None).unwrap();
        let lida = ler(&banco).unwrap();
        assert_eq!((lida.conexao.clone(), lida.colunas, lida.abrir_gaveta, lida.pino_da_gaveta), (configuracao.conexao.clone(), 42, QuandoAbrirAGaveta::Sempre, 1));
        let guardado: String = banco.com(|c| c.query_row("SELECT valor FROM configuracao WHERE chave = ?1", [CHAVE], |l| l.get(0))).unwrap();
        let json: serde_json::Value = serde_json::from_str(&guardado).unwrap();
        assert!(json.get("senha").is_none() && json["tem_senha"] == false);
        assert!(json["conexao"].get("senha").is_none());

        // Configuração inválida não é gravada.
        let invalida = ConfiguracaoImpressora { colunas: 5, ..configuracao };
        assert_eq!(salvar(&banco, &invalida, None).unwrap_err().codigo, "impressora_invalida");
        assert_eq!(ler(&banco).unwrap().colunas, 42);
    }

    #[test]
    fn pagina_de_teste_cabe_na_largura() {
        let configuracao = ConfiguracaoImpressora { colunas: 32, ..Default::default() };
        let linhas = pagina_de_teste(&configuracao);
        assert!(linhas.iter().filter(|l| !l.grande && l.alinhamento == Alinhamento::Esquerda && l.texto.starts_with(['-', '0'])).all(|l| l.texto.chars().count() == 32));
    }
}
