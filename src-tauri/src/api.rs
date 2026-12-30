//! Cliente de `/api/pdv/v1`. O contrato está em `docs/api-pdv/README.md`.

use std::time::Duration;

use reqwest::{Client, RequestBuilder, redirect::Policy};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::erro::{Erro, Resultado};

pub const PROTOCOLO: u32 = 1;

#[derive(Debug, Deserialize)]
pub struct Status {
    pub servico: String,
    pub protocolo: u32,
    pub protocolo_minimo: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Terminal {
    pub id: u64,
    pub codigo: String,
    pub nome: String,
    #[serde(default)]
    pub removido: bool,
}

#[derive(Debug, Deserialize)]
pub struct Ativacao {
    pub dispositivo_id: String,
    pub terminal: Terminal,
    pub chave_publica_servidor: String,
}

#[derive(Debug, Deserialize)]
pub struct Token {
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Operador {
    pub id: u64,
    pub nome: String,
    pub email: String,
}

#[derive(Debug, Deserialize)]
struct Operadores {
    operadores: Vec<Operador>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pessoa {
    pub id: u64,
    pub nome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Permissoes {
    pub administrador: bool,
    pub aplicar_desconto: bool,
    pub cancelar_venda: bool,
    /// Gerente: pode ver e alterar as configurações do PDV.
    #[serde(default)]
    pub configurar_pdv: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Centro {
    pub id: u64,
    pub nome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanoEntrada {
    pub id: u64,
    pub codigo: String,
    pub nome: String,
    pub rotulo: String,
}

/// Listas para o gerente escolher na configuração do caixa.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpcoesPdv {
    pub centros: Vec<Centro>,
    pub planos_entrada: Vec<PlanoEntrada>,
}

/// Situação do certificado digital da empresa, só para conferência: quem o troca é o sistema web.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CertificadoFiscal {
    pub nome: Option<String>,
    pub validade: Option<String>,
    pub dias_restantes: Option<i64>,
    /// `valido`, `vencendo`, `vencido` ou `desconhecida`.
    pub situacao: String,
}

/// Configuração da NFC-e guardada no servidor (`GET /nfce/configuracao`). O CSC nunca chega inteiro.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfiguracaoNfce {
    pub modulo_ativo: bool,
    pub ativo: bool,
    pub serie: Option<i64>,
    pub proximo_numero: Option<i64>,
    pub csc_id: Option<String>,
    pub csc_preenchido: bool,
    pub csc_final: Option<String>,
    /// `homologacao` ou `producao`; `None` se ainda não foi escolhido.
    pub ambiente: Option<String>,
    pub token_configurado: bool,
    pub certificado: CertificadoFiscal,
    pub politica: Option<String>,
    /// O servidor usa o IntegraNotas simulado: as notas não têm valor fiscal.
    pub simulado: bool,
    pub pronto: bool,
    pub pendencias: Vec<String>,
    pub pode_editar: bool,
}

/// `data` da resposta de `POST /vendas/{id}/nfce`.
#[derive(Debug, Clone, Deserialize)]
pub struct NotaEmitida {
    pub id: i64,
    pub numero: Option<i64>,
    pub serie: Option<i64>,
    pub chave: Option<String>,
    pub contingencia: bool,
    #[serde(default)]
    #[allow(dead_code)]
    pub reaproveitada: bool,
    pub imprimivel: bool,
}

/// O emissor recusou a nota (`422`): o motivo vem em `codigo`, `mensagem` (orientação) e `erros` (detalhes).
#[derive(Debug, Clone)]
pub struct RecusaDaNfce {
    pub codigo: String,
    pub mensagem: String,
    pub erros: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct SituacoesDasVendas {
    pub vendas: Vec<SituacaoDaVenda>,
}

#[derive(Debug, Deserialize)]
pub struct SituacaoDaVenda {
    pub operacao_id: String,
    pub cancelada: bool,
    pub cliente: Option<String>,
    pub nota: Option<SituacaoDaNota>,
}

/// Situação de uma nota no servidor (`GET /nfce/{id}` e cancelamento).
#[derive(Debug, Clone, Deserialize)]
pub struct SituacaoDaNota {
    pub id: i64,
    pub numero: Option<i64>,
    pub serie: Option<i64>,
    pub chave: Option<String>,
    /// `AUTORIZADO`, `EM PROCESSAMENTO`, `REJEITADO`, `CANCELADO`, `DENEGADA` ou `EM CADASTRO`.
    pub status: String,
    pub contingencia: bool,
    pub mensagem: Option<String>,
    pub tem_danfe: bool,
    #[allow(dead_code)]
    pub tem_xml: bool,
}

/// NFC-e da empresa esperando a SEFAZ (`GET /nfce/contingencia`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotaEmContingencia {
    pub id: i64,
    pub numero: Option<i64>,
    pub serie: Option<i64>,
    pub valor: Option<f64>,
    /// Há quantas horas a nota espera.
    pub horas: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SituacaoDaContingencia {
    pub quantidade: i64,
    pub horas_da_mais_antiga: i64,
    /// A transmissão está perto do prazo da SEFAZ (20 h ou mais de espera).
    pub urgente: bool,
    pub notas: Vec<NotaEmContingencia>,
}

/// Resultado de `POST /nfce/contingencia/transmitir`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoDaTransmissao {
    pub pendentes: i64,
    pub autorizadas: i64,
    pub rejeitadas: i64,
    pub aguardando: i64,
    pub mensagem: String,
    pub situacao: SituacaoDaContingencia,
}

/// Resultado de `POST /nfce/{id}/consultas`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoDaConsulta {
    pub ok: bool,
    pub mensagem: String,
    pub status: String,
}

/// Quanto esperar pela emissão antes de oferecer a contingência ao operador. A chamada que ficou sem resposta pode ter
/// terminado no servidor: repetir devolve a nota já emitida (`reaproveitada`), nunca uma segunda.
const ESPERA_DA_EMISSAO: Duration = Duration::from_secs(30);

/// Erros de `errors` do emissor: texto solto ou lista de textos (cadastro do produto).
fn textos_dos_erros(erros: &Value) -> Vec<String> {
    match erros {
        Value::String(texto) => vec![texto.clone()],
        Value::Array(itens) => itens.iter().flat_map(textos_dos_erros).collect(),
        _ => Vec::new(),
    }
}

#[derive(Debug, Deserialize)]
pub struct Sessao {
    pub token: String,
    pub operador: Pessoa,
    pub permissoes: Permissoes,
    pub desconto_maximo_percentual: String,
}

/// Um registro do catálogo. `removido` apaga o registro local; senão `dados` substitui o que houver.
#[derive(Debug, Clone, Deserialize)]
pub struct ItemCatalogo {
    pub tipo: String,
    pub id: i64,
    pub removido: bool,
    pub dados: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct PaginaCatalogo {
    /// Texto opaco: guarde-o junto com os itens e envie-o na próxima página.
    pub cursor: String,
    pub tem_mais: bool,
    pub itens: Vec<ItemCatalogo>,
}

/// Erro de `/dispositivos/tokens`, com o relógio do servidor quando o do computador está fora.
pub struct ErroDeToken {
    pub erro: Erro,
    pub agora_ms: Option<i64>,
}

pub struct Api {
    cliente: Client,
    base: String,
}

#[derive(Debug, Deserialize)]
pub struct SaldoDeEstoque {
    pub id: i64,
    pub saldo: String,
}

#[derive(Debug, Deserialize)]
pub struct PaginaDeSaldos {
    pub calculado_em: Option<String>,
    pub saldos: Vec<SaldoDeEstoque>,
    /// Id para pedir a próxima página; `None` na última.
    pub proximo: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClienteBuscado {
    pub id: i64,
    pub nome: String,
    pub documento: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ListaDeClientes {
    clientes: Vec<ClienteBuscado>,
}

/// Recusa de validação do servidor (`errors` por campo): a primeira mensagem de cada campo, em uma frase só.
fn mensagens_de_validacao(corpo: &Value) -> Option<String> {
    let campos = corpo["errors"].as_object()?;
    let mensagens: Vec<&str> = campos
        .values()
        .filter_map(|mensagens| mensagens.get(0).and_then(Value::as_str))
        .collect();
    (!mensagens.is_empty()).then(|| mensagens.join(" "))
}

/// Codifica para uso em query string: mantém só letras, números e `-._~`.
fn codificar(texto: &str) -> String {
    texto
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            outro => format!("%{outro:02X}"),
        })
        .collect()
}

impl Api {
    pub fn nova(url: &str) -> Resultado<Self> {
        let cliente = Client::builder()
            .timeout(Duration::from_secs(15))
            // Um redirecionamento levaria o código ou o token para outro endereço.
            .redirect(Policy::none())
            .user_agent(concat!("ClickFinancasPDV/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| Erro::novo("rede", format!("Não foi possível preparar a conexão: {e}")))?;

        Ok(Self {
            cliente,
            base: format!("{url}/api/pdv/v1"),
        })
    }

    pub async fn status(&self) -> Resultado<Status> {
        self.enviar(self.cliente.get(format!("{}/status", self.base)))
            .await
            .map_err(|(erro, _)| erro)
    }

    pub async fn ativar(
        &self,
        codigo: &str,
        chave_publica: &str,
        nome_maquina: &str,
    ) -> Resultado<Ativacao> {
        let corpo = json!({
            "codigo": codigo,
            "chave_publica": chave_publica,
            "nome_maquina": nome_maquina,
            "versao_app": env!("CARGO_PKG_VERSION"),
        });
        let pedido = self
            .cliente
            .post(format!("{}/ativacoes", self.base))
            .json(&corpo);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    pub async fn token(
        &self,
        dispositivo_id: &str,
        instante_ms: i64,
        assinatura: &str,
    ) -> Result<Token, ErroDeToken> {
        let corpo = json!({ "dispositivo_id": dispositivo_id, "instante_ms": instante_ms, "assinatura": assinatura });
        let pedido = self
            .cliente
            .post(format!("{}/dispositivos/tokens", self.base))
            .json(&corpo);

        self.enviar(pedido)
            .await
            .map_err(|(erro, corpo)| ErroDeToken {
                erro,
                agora_ms: corpo["agora_ms"].as_i64(),
            })
    }

    pub async fn terminal(&self, token: &str) -> Resultado<Value> {
        let pedido = self
            .cliente
            .get(format!("{}/terminal", self.base))
            .bearer_auth(token);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    pub async fn operadores(&self, token: &str) -> Resultado<Vec<Operador>> {
        let pedido = self
            .cliente
            .get(format!("{}/operadores", self.base))
            .bearer_auth(token);
        self.enviar::<Operadores>(pedido)
            .await
            .map(|r| r.operadores)
            .map_err(|(erro, _)| erro)
    }

    pub async fn entrar(&self, token: &str, email: &str, senha: &str) -> Resultado<Sessao> {
        let corpo = json!({ "email": email, "password": senha });
        let pedido = self
            .cliente
            .post(format!("{}/sessoes", self.base))
            .bearer_auth(token)
            .json(&corpo);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    pub async fn opcoes(&self, token: &str, token_do_operador: &str) -> Resultado<OpcoesPdv> {
        let pedido = self
            .cliente
            .get(format!("{}/configuracoes-pdv/opcoes", self.base))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    pub async fn sair(&self, token: &str, token_do_operador: &str) -> Resultado<()> {
        let pedido = self
            .cliente
            .delete(format!("{}/sessoes", self.base))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador);
        // `204` não tem corpo.
        self.enviar::<Value>(pedido)
            .await
            .map(|_| ())
            .map_err(|(erro, _)| erro)
    }

    pub async fn desvincular(&self, token: &str) -> Resultado<()> {
        let pedido = self
            .cliente
            .delete(format!("{}/dispositivos", self.base))
            .bearer_auth(token);
        // `204` não tem corpo.
        self.enviar::<Value>(pedido)
            .await
            .map(|_| ())
            .map_err(|(erro, _)| erro)
    }

    /// Envia até 50 operações. Devolve a situação de cada uma, na mesma ordem.
    pub async fn lote(&self, token: &str, operacoes: &[Value]) -> Resultado<Vec<Value>> {
        #[derive(Deserialize)]
        struct Lote {
            operacoes: Vec<Value>,
        }
        let pedido = self
            .cliente
            .post(format!("{}/operacoes/lote", self.base))
            .bearer_auth(token)
            .json(&json!({ "operacoes": operacoes }));
        self.enviar::<Lote>(pedido)
            .await
            .map(|lote| lote.operacoes)
            .map_err(|(erro, _)| erro)
    }

    /// Uma página do catálogo: tudo o que mudou depois de `cursor`, ou tudo se ele for `None`.
    pub async fn catalogo(
        &self,
        token: &str,
        cursor: Option<&str>,
        limite: u32,
    ) -> Resultado<PaginaCatalogo> {
        // O cursor é texto opaco: codificado aqui para não depender do formato dele.
        let mut url = format!("{}/catalogo?limite={limite}", self.base);
        if let Some(cursor) = cursor {
            url.push_str("&cursor=");
            url.push_str(&codificar(cursor));
        }
        let pedido = self.cliente.get(url).bearer_auth(token);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    /// Uma página dos saldos de estoque (até 1000 produtos), a partir do id `apos`.
    pub async fn saldos(&self, token: &str, apos: Option<i64>, limite: u32) -> Resultado<PaginaDeSaldos> {
        let mut url = format!("{}/estoque/saldos?limite={limite}", self.base);
        if let Some(apos) = apos {
            url.push_str(&format!("&apos={apos}"));
        }
        self.enviar(self.cliente.get(url).bearer_auth(token)).await.map_err(|(erro, _)| erro)
    }

    /// Clientes por nome ou documento (mínimo de 3 caracteres, até 20 resultados). Só com conexão.
    pub async fn clientes(&self, token: &str, token_do_operador: &str, busca: &str) -> Resultado<Vec<ClienteBuscado>> {
        let pedido = self
            .cliente
            .get(format!("{}/clientes?busca={}", self.base, codificar(busca)))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador);
        let lista: ListaDeClientes = self.enviar(pedido).await.map_err(|(erro, _)| erro)?;
        Ok(lista.clientes)
    }

    pub async fn nfce_configuracao(&self, token: &str, token_do_operador: &str) -> Resultado<ConfiguracaoNfce> {
        let pedido = self
            .cliente
            .get(format!("{}/nfce/configuracao", self.base))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    pub async fn nfce_produtos_incompletos(&self, token: &str, token_do_operador: &str) -> Resultado<ProdutosIncompletos> {
        let pedido = self
            .cliente
            .get(format!("{}/nfce/produtos-incompletos", self.base))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    pub async fn salvar_nfce_configuracao(
        &self,
        token: &str,
        token_do_operador: &str,
        dados: &Value,
    ) -> Resultado<ConfiguracaoNfce> {
        let pedido = self
            .cliente
            .put(format!("{}/nfce/configuracao", self.base))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador)
            .json(dados);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    /// Pede a NFC-e da venda. `Ok(Err(recusa))` é a recusa do emissor (`422`), um desfecho normal; qualquer outra
    /// falha (rede, `409`) é erro. Repetir a mesma chamada é seguro: a nota já emitida volta com `reaproveitada`.
    pub async fn emitir_nfce(
        &self,
        token: &str,
        token_do_operador: &str,
        venda: &str,
        cpf: Option<&str>,
        email: Option<&str>,
        motivo_da_contingencia: Option<&str>,
    ) -> Resultado<Result<NotaEmitida, RecusaDaNfce>> {
        let pedido = self
            .cliente
            .post(format!("{}/vendas/{venda}/nfce", self.base))
            .timeout(ESPERA_DA_EMISSAO)
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador)
            .json(&json!({
                "cpf": cpf,
                "email": email,
                "contingencia": motivo_da_contingencia.is_some(),
                "motivo_contingencia": motivo_da_contingencia,
            }));
        match self.enviar::<Value>(pedido).await {
            Ok(corpo) => serde_json::from_value(corpo["data"].clone()).map(Ok).map_err(|_| {
                Erro::novo("resposta_invalida", "O servidor respondeu em um formato inesperado.")
            }),
            Err((erro, corpo)) if corpo["sucesso"] == false && corpo["errors"].is_array() => {
                Ok(Err(RecusaDaNfce {
                    codigo: corpo["codigo"].as_str().unwrap_or("nfce_recusada").to_string(),
                    mensagem: erro.mensagem,
                    erros: textos_dos_erros(&corpo["errors"]),
                }))
            }
            Err((erro, _)) => Err(erro),
        }
    }

    /// Situação, no servidor, de vendas já enviadas por este terminal.
    pub async fn situacoes_das_vendas(&self, token: &str, token_do_operador: &str, vendas: &[&str]) -> Resultado<SituacoesDasVendas> {
        let pedido = self
            .cliente
            .post(format!("{}/vendas/situacoes", self.base))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador)
            .json(&json!({ "vendas": vendas }));
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    pub async fn contingencia(&self, token: &str, token_do_operador: &str) -> Resultado<SituacaoDaContingencia> {
        let pedido = self
            .cliente
            .get(format!("{}/nfce/contingencia", self.base))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    /// Pede ao servidor para transmitir todas as notas em contingência da empresa.
    pub async fn transmitir_contingencia(&self, token: &str, token_do_operador: &str) -> Resultado<ResultadoDaTransmissao> {
        let pedido = self
            .cliente
            .post(format!("{}/nfce/contingencia/transmitir", self.base))
            .timeout(Duration::from_secs(120))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    pub async fn consultar_contingencia(&self, token: &str, token_do_operador: &str, id: i64) -> Resultado<ResultadoDaConsulta> {
        let pedido = self
            .cliente
            .post(format!("{}/nfce/{id}/consultas", self.base))
            .timeout(Duration::from_secs(60))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    pub async fn nfce(&self, token: &str, token_do_operador: &str, id: i64) -> Resultado<SituacaoDaNota> {
        let pedido = self
            .cliente
            .get(format!("{}/nfce/{id}", self.base))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador);
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    /// `danfe` (PDF) ou `xml` da nota.
    pub async fn arquivo_da_nfce(&self, token: &str, token_do_operador: &str, id: i64, tipo: &str) -> Resultado<Vec<u8>> {
        let resposta = self
            .cliente
            .get(format!("{}/nfce/{id}/{tipo}", self.base))
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador)
            .header("X-PDV-Protocolo", PROTOCOLO.to_string())
            .send()
            .await
            .map_err(|_| Erro::novo("sem_conexao", "Não foi possível falar com o ClickFinanças. Confira a internet."))?;
        let status = resposta.status();
        if status.is_success() {
            return resposta
                .bytes()
                .await
                .map(|bytes| bytes.to_vec())
                .map_err(|_| Erro::novo("sem_conexao", "O arquivo não chegou completo. Tente de novo."));
        }
        let corpo: Value = resposta.json().await.unwrap_or(Value::Null);
        Err(Erro::novo(
            corpo["codigo"].as_str().map(str::to_string).unwrap_or_else(|| format!("http_{}", status.as_u16())),
            corpo["message"].as_str().unwrap_or("O servidor não entregou o arquivo da nota.").to_string(),
        ))
    }

    pub async fn cancelar_nfce(
        &self,
        token: &str,
        token_do_operador: &str,
        id: i64,
        justificativa: &str,
    ) -> Resultado<SituacaoDaNota> {
        let pedido = self
            .cliente
            .post(format!("{}/nfce/{id}/cancelamentos", self.base))
            .timeout(ESPERA_DA_EMISSAO)
            .bearer_auth(token)
            .header("X-PDV-Operador", token_do_operador)
            .json(&json!({ "justificativa": justificativa }));
        self.enviar(pedido).await.map_err(|(erro, _)| erro)
    }

    /// Em caso de erro devolve também o corpo, que pode trazer dados para a recuperação.
    async fn enviar<T: DeserializeOwned>(
        &self,
        pedido: RequestBuilder,
    ) -> Result<T, (Erro, Value)> {
        let resposta = pedido
            .header("Accept", "application/json")
            .header("X-PDV-Protocolo", PROTOCOLO.to_string())
            .send()
            .await
            .map_err(|falha| {
                // O servidor foi alcançado mas não respondeu a tempo: diferente de estar sem internet.
                let erro = if falha.is_timeout() && !falha.is_connect() {
                    Erro::novo("sem_resposta", "O servidor demorou para responder.")
                } else {
                    Erro::novo(
                        "sem_conexao",
                        "Não foi possível falar com o ClickFinanças. Confira a internet.",
                    )
                };
                (erro, Value::Null)
            })?;

        let status = resposta.status();
        let corpo: Value = resposta.json().await.unwrap_or(Value::Null);

        if status.is_success() {
            return serde_json::from_value(corpo).map_err(|_| {
                let erro = Erro::novo(
                    "resposta_invalida",
                    "O servidor respondeu em um formato inesperado.",
                );
                (erro, Value::Null)
            });
        }

        let codigo = corpo["codigo"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| match status.as_u16() {
                422 => "dados_invalidos".into(),
                429 => "muitas_tentativas".into(),
                _ => format!("http_{}", status.as_u16()),
            });
        let mensagem = match status.as_u16() {
            429 if corpo["codigo"].is_null() => "Muitas tentativas. Aguarde um minuto.".to_string(),
            422 if mensagens_de_validacao(&corpo).is_some() => {
                mensagens_de_validacao(&corpo).unwrap_or_default()
            }
            _ => corpo["message"]
                .as_str()
                .filter(|texto| !texto.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("O servidor respondeu com o erro {}.", status.as_u16())),
        };

        Err((Erro::novo(codigo, mensagem), corpo))
    }
}

/// Produto cujo cadastro fiscal levaria a NFC-e à rejeição.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProdutoIncompleto {
    pub id: i64,
    pub nome: String,
    pub problemas: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProdutosIncompletos {
    pub verificados: i64,
    pub produtos: Vec<ProdutoIncompleto>,
}
