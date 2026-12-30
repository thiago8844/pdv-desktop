//! Fluxo completo contra um servidor falso que confere a assinatura como a API.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
};

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde_json::json;
use tauri::async_runtime::block_on;

use serde_json::Value;

use crate::{
    ativacao::{
        Dispositivo, TokenGuardado, ativar, atualizar, desvincular, estado, mensagem_do_token,
    },
    banco::Banco,
    cofre::Cofre,
    erro::{Erro, Resultado},
    sessao,
};

const RELOGIO_DO_SERVIDOR: i64 = 1_000;

#[derive(Default)]
struct CofreEmMemoria(Mutex<Option<String>>);

impl Cofre for CofreEmMemoria {
    fn guardar(&self, segredo: &str) -> Resultado<()> {
        *self.0.lock().unwrap() = Some(segredo.into());
        Ok(())
    }

    fn ler(&self) -> Resultado<String> {
        self.0
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| Erro::novo("cofre_indisponivel", "vazio"))
    }

    fn apagar(&self) -> Resultado<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
struct Servidor {
    chave_publica: Option<[u8; 32]>,
    revogado: bool,
    /// Quando ligado, o próximo pedido com cursor recebe `410 catalogo_reiniciar` (e desliga).
    expirar_cursor: bool,
    /// Configuração da NFC-e que `GET /nfce/configuracao` devolve (o `PUT` a altera).
    nfce: Value,
    incompletos: Value,
    /// Respostas que `POST /vendas/{id}/nfce` dá, em ordem (a última se repete); sem nenhuma, autoriza a nota 500.
    emissoes: Vec<(u16, Value)>,
    chamadas_de_emissao: usize,
    corpos_de_emissao: Vec<Value>,
    /// O que `GET /nfce/31` devolve.
    situacao_da_nota: Value,
    /// Quantas vezes o DANFE foi baixado.
    downloads_do_danfe: usize,
    /// O que `GET /nfce/contingencia` devolve.
    contingencia: Value,
    /// Empresa bloqueada no painel: tudo menos `GET /status` responde 423.
    bloqueado: bool,
}

impl Servidor {
    fn responder(&mut self, rota: &str, corpo: Value) -> (u16, Value) {
        if self.bloqueado && rota != "GET /api/pdv/v1/status" {
            return (
                423,
                json!({"codigo": "tenant_bloqueado", "message": "O acesso desta empresa está suspenso. Entre em contato com o suporte."}),
            );
        }
        match rota {
            "GET /api/pdv/v1/status" => (
                200,
                json!({"servico": "clickfinancas-pdv", "protocolo": 1, "protocolo_minimo": 1}),
            ),
            "POST /api/pdv/v1/ativacoes" if corpo["codigo"] == "K7QF-3MZP" => {
                let publica = STANDARD
                    .decode(corpo["chave_publica"].as_str().unwrap())
                    .unwrap();
                self.chave_publica = Some(publica.try_into().unwrap());
                (
                    201,
                    json!({"dispositivo_id": "01abc", "terminal": {"id": 1, "codigo": "principal", "nome": "Caixa 1"}, "chave_publica_servidor": "x"}),
                )
            }
            "POST /api/pdv/v1/ativacoes" => (
                422,
                json!({"codigo": "codigo_invalido", "message": "Código inválido."}),
            ),
            "POST /api/pdv/v1/dispositivos/tokens" => {
                if self.revogado {
                    return (
                        403,
                        json!({"codigo": "dispositivo_revogado", "message": "Revogado."}),
                    );
                }
                let instante = corpo["instante_ms"].as_i64().unwrap();
                let assinatura = STANDARD
                    .decode(corpo["assinatura"].as_str().unwrap())
                    .unwrap();
                VerifyingKey::from_bytes(&self.chave_publica.unwrap())
                    .unwrap()
                    .verify(
                        mensagem_do_token("01abc", instante).as_bytes(),
                        &Signature::from_slice(&assinatura).unwrap(),
                    )
                    .expect("assinatura confere");
                if instante != RELOGIO_DO_SERVIDOR {
                    return (
                        401,
                        json!({"codigo": "instante_invalido", "message": "Relógio.", "agora_ms": RELOGIO_DO_SERVIDOR}),
                    );
                }
                (201, json!({"token": "t"}))
            }
            "GET /api/pdv/v1/operadores" => (
                200,
                json!({"operadores": [{"id": 7, "nome": "Maria", "email": "maria@loja.com"}]}),
            ),
            "POST /api/pdv/v1/sessoes"
                if corpo["password"] == "certa" || corpo["password"] == "gerente" =>
            {
                let gerente = corpo["password"] == "gerente";
                (
                    201,
                    json!({
                        "token": "op", "operador": {"id": 7, "nome": "Maria"},
                        "permissoes": {"administrador": false, "aplicar_desconto": true, "cancelar_venda": false, "configurar_pdv": gerente},
                        "desconto_maximo_percentual": "10.00"
                    }),
                )
            }
            r if r.starts_with("POST /api/pdv/v1/vendas/") && r.ends_with("/nfce") => {
                self.chamadas_de_emissao += 1;
                self.corpos_de_emissao.push(corpo);
                match self.emissoes.len() {
                    0 => (
                        200,
                        json!({"sucesso": true, "message": "NFC-e emitida com sucesso.",
                            "data": {"id": 31, "numero": 500, "serie": 1, "chave": "3".repeat(44), "contingencia": false, "reaproveitada": false, "imprimivel": true}}),
                    ),
                    1 => self.emissoes[0].clone(),
                    _ => self.emissoes.remove(0),
                }
            }
            "GET /api/pdv/v1/nfce/contingencia" => (200, self.contingencia.clone()),
            "POST /api/pdv/v1/nfce/contingencia/transmitir" => {
                // A SEFAZ voltou: tudo o que estava esperando é autorizado.
                self.situacao_da_nota["status"] = json!("AUTORIZADO");
                self.situacao_da_nota["contingencia"] = json!(false);
                let situacao = json!({"quantidade": 0, "horas_da_mais_antiga": 0, "urgente": false, "notas": []});
                self.contingencia = situacao.clone();
                (200, json!({"pendentes": 2, "autorizadas": 1, "rejeitadas": 0, "aguardando": 1, "mensagem": "1 autorizada(s), 0 rejeitada(s), 1 ainda aguardando.", "situacao": situacao}))
            }
            "POST /api/pdv/v1/nfce/31/consultas" => (200, json!({"ok": true, "mensagem": "NFC-e autorizada pela SEFAZ.", "status": "AUTORIZADO"})),
            "GET /api/pdv/v1/nfce/31/danfe" => {
                self.downloads_do_danfe += 1;
                (200, json!("%PDF-1.4 danfe de teste"))
            }
            "GET /api/pdv/v1/nfce/31/xml" => (200, json!("<?xml version=\"1.0\"?><nfeProc/>")),
            "GET /api/pdv/v1/nfce/31" => (200, self.situacao_da_nota.clone()),
            "POST /api/pdv/v1/nfce/31/cancelamentos" => {
                let mut situacao = self.situacao_da_nota.clone();
                situacao["status"] = json!("CANCELADO");
                (200, situacao)
            }
            "GET /api/pdv/v1/nfce/produtos-incompletos" => {
                if self.incompletos.is_null() {
                    (500, json!({"message": "erro"}))
                } else {
                    (200, self.incompletos.clone())
                }
            }
            "GET /api/pdv/v1/nfce/configuracao" => (200, self.nfce.clone()),
            "PUT /api/pdv/v1/nfce/configuracao" => {
                if corpo["nfce_numero"] == 1 {
                    return (
                        422,
                        json!({"message": "A última nota desta série já usou o número 20. Informe 21 ou mais. (and 1 more error)",
                            "errors": {"nfce_numero": ["A última nota desta série já usou o número 20. Informe 21 ou mais."], "nfce_csc_id": ["O ID do CSC pode ter no máximo 10 caracteres."]}}),
                    );
                }
                self.nfce["ativo"] = corpo["nfce_ativo"].clone();
                self.nfce["serie"] = corpo["nfce_serie"].clone();
                self.nfce["proximo_numero"] = corpo["nfce_numero"].clone();
                self.nfce["csc_id"] = corpo["nfce_csc_id"].clone();
                self.nfce["csc_preenchido"] = json!(true);
                self.nfce["csc_final"] = json!(corpo["nfce_csc"].as_str().filter(|c| !c.is_empty()).map(|c| c[c.len().saturating_sub(4)..].to_string()).unwrap_or_else(|| "1234".into()));
                (200, self.nfce.clone())
            }
            "GET /api/pdv/v1/configuracoes-pdv/opcoes" => (
                200,
                json!({
                    "centros": [{"id": 1, "nome": "Loja principal"}],
                    "planos_entrada": [{"id": 40, "codigo": "1.1.01", "nome": "Vendas", "rotulo": "1.1.01 - Vendas"}]
                }),
            ),
            "POST /api/pdv/v1/sessoes" => (
                422,
                json!({"codigo": "credenciais_invalidas", "message": "E-mail ou senha incorretos."}),
            ),
            "DELETE /api/pdv/v1/dispositivos" => (204, Value::Null),
            "DELETE /api/pdv/v1/sessoes" => (204, Value::Null),
            "POST /api/pdv/v1/operacoes/lote" => {
                let resultados: Vec<Value> = corpo["operacoes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|op| json!({"id": op["id"], "situacao": "confirmada", "servidor": {"caixa_id": 99}, "divergencias": [], "erro": null}))
                    .collect();
                (200, json!({"operacoes": resultados}))
            }
            r if r.starts_with("GET /api/pdv/v1/estoque/saldos?limite=1000&apos=12") => (
                200,
                json!({"calculado_em": "2026-12-22T11:00:00-03:00", "saldos": [{"id": 31, "saldo": "-2.00000"}], "proximo": null}),
            ),
            r if r.starts_with("GET /api/pdv/v1/estoque/saldos") => (
                200,
                json!({"calculado_em": "2026-12-22T11:00:00-03:00", "saldos": [{"id": 12, "saldo": "19.00000"}], "proximo": 12}),
            ),
            r if r.starts_with("GET /api/pdv/v1/clientes?busca=zul") => (
                200,
                json!({"clientes": [{"id": 5, "nome": "Zuleide", "documento": "123.456.789-09"}]}),
            ),
            r if r.starts_with("GET /api/pdv/v1/clientes") => (200, json!({"clientes": []})),
            r if r.starts_with("GET /api/pdv/v1/catalogo") => match r.split_once("&cursor=") {
                None => (
                    200,
                    json!({"cursor": "1-2", "tem_mais": true, "itens": [
                        {"tipo": "produto", "id": 12, "removido": false, "dados": {"nome": "Jogo de copos", "codigo": "1001", "codigo_barras": "7896603440960", "estoque_inteiro": true, "preco": "45.90000"}},
                        {"tipo": "produto", "id": 31, "removido": false, "dados": {"nome": "Vaso"}},
                        {"tipo": "forma_pagamento", "id": 3, "removido": false, "dados": {"nome": "Dinheiro", "tipo": "DINHEIRO", "somente_avista": true, "parcelamentos": [{"id": 8, "grupo": "Padrão", "numero_parcelas": 1, "taxa": "0.00", "acrescimo": "0.00", "prazo_recebimento": 0}]}},
                        {"tipo": "forma_pagamento", "id": 4, "removido": false, "dados": {"nome": "Cartão de crédito", "tipo": "CARTÃO", "somente_avista": false, "parcelamentos": [
                            {"id": 12, "grupo": "Padrão", "numero_parcelas": 3, "taxa": "3.50", "acrescimo": "10.00", "prazo_recebimento": 30},
                            {"id": 11, "grupo": "Padrão", "numero_parcelas": 1, "taxa": "2.00", "acrescimo": "0.00", "prazo_recebimento": 1}]}},
                        {"tipo": "forma_pagamento", "id": 5, "removido": false, "dados": {"nome": "Pix", "tipo": "PIX", "somente_avista": true, "parcelamentos": [
                            {"id": 13, "grupo": "Padrão", "numero_parcelas": 1, "taxa": "0.00", "acrescimo": "0.00", "prazo_recebimento": 0},
                            {"id": 15, "grupo": "Padrão", "numero_parcelas": 2, "taxa": "0.00", "acrescimo": "0.00", "prazo_recebimento": 0}]}},
                        {"tipo": "forma_pagamento", "id": 6, "removido": false, "dados": {"nome": "Boleto", "tipo": "BOLETO", "somente_avista": false, "parcelamentos": [
                            {"id": 14, "grupo": "Padrão", "numero_parcelas": 1, "taxa": "0.00", "acrescimo": "0.00", "prazo_recebimento": 0}]}}
                    ]}),
                ),
                Some(_) if self.expirar_cursor => {
                    self.expirar_cursor = false;
                    (410, json!({"codigo": "catalogo_reiniciar", "message": "Recomece."}))
                }
                Some(_) => (
                    200,
                    json!({"cursor": "2-9", "tem_mais": false, "itens": [
                        {"tipo": "produto", "id": 31, "removido": true, "dados": null},
                        {"tipo": "vendedor", "id": 5, "removido": false, "dados": {"nome": "Maria"}}
                    ]}),
                ),
            },
            "GET /api/pdv/v1/terminal" => (
                200,
                json!({
                    "terminal": {"id": 1, "codigo": "principal", "nome": "Balcão", "removido": false, "centro_custo_id": 1},
                    "configurado": true,
                    "opcoes": {"modo_busca": "pesquisa", "desconto_maximo_percentual": 15},
                    "impressao": {"comprovante": "CLIQUE", "nota_promissoria": "DESATIVADO", "nfce": "nfc_perguntar"}
                }),
            ),
            _ => (404, json!({})),
        }
    }
}

fn subir(servidor: Arc<Mutex<Servidor>>) -> String {
    let ouvinte = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", ouvinte.local_addr().unwrap());

    std::thread::spawn(move || {
        for conexao in ouvinte.incoming() {
            let mut conexao = conexao.unwrap();
            let mut leitor = BufReader::new(conexao.try_clone().unwrap());
            let (mut primeira, mut tamanho) = (String::new(), 0);
            leitor.read_line(&mut primeira).unwrap();
            loop {
                let mut linha = String::new();
                leitor.read_line(&mut linha).unwrap();
                if let Some(valor) = linha.to_ascii_lowercase().strip_prefix("content-length:") {
                    tamanho = valor.trim().parse().unwrap();
                }
                if linha == "\r\n" {
                    break;
                }
            }
            let mut corpo = vec![0; tamanho];
            leitor.read_exact(&mut corpo).unwrap();
            let rota = primeira.rsplit_once(' ').unwrap().0;
            let (status, resposta) = servidor
                .lock()
                .unwrap()
                .responder(rota, serde_json::from_slice(&corpo).unwrap_or(Value::Null));
            // Texto puro vira o corpo como está (arquivos); o resto é JSON.
            let texto = match &resposta {
                Value::String(texto) => texto.clone(),
                outro => outro.to_string(),
            };
            write!(conexao, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{texto}", texto.len()).unwrap();
        }
    });

    url
}

fn chave_para(url: &str, codigo: &str) -> String {
    format!(
        "CFPDV1.{}",
        URL_SAFE_NO_PAD.encode(json!({"url": url, "codigo": codigo}).to_string())
    )
}

#[test]
fn ativa_baixa_os_dados_e_reconhece_a_revogacao() {
    let servidor = Arc::new(Mutex::new(Servidor::default()));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());

    let mut token = TokenGuardado::default();

    block_on(async {
        assert!(estado(&banco).unwrap().is_none());

        ativar(
            &banco,
            &cofre,
            &chave_para(&url, "K7QF-3MZP"),
            "PC do balcão",
            true,
        )
        .await
        .unwrap();
        let repetida = ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await;
        assert_eq!(repetida.unwrap_err().codigo, "ja_ativado");

        atualizar(
            &banco,
            &mut Dispositivo {
                cofre: &cofre,
                token: &mut token,
            },
        )
        .await
        .unwrap();
        let atual = estado(&banco).unwrap().unwrap();
        assert_eq!(atual.terminal.nome, "Balcão");
        assert_eq!(atual.dados.unwrap()["configurado"], true);

        servidor.lock().unwrap().revogado = true;
        // Sem token guardado, o pedido do próximo revela a revogação.
        token = TokenGuardado::default();
        let erro = atualizar(
            &banco,
            &mut Dispositivo {
                cofre: &cofre,
                token: &mut token,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(erro.codigo, "dispositivo_revogado");
        assert!(estado(&banco).unwrap().unwrap().revogado);
    });
}

#[test]
fn codigo_recusado_nao_deixa_o_computador_vinculado() {
    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());

    let erro = block_on(ativar(
        &banco,
        &cofre,
        &chave_para(&url, "ERRADO"),
        "PC",
        true,
    ))
    .unwrap_err();

    assert_eq!(erro.codigo, "codigo_invalido");
    assert!(estado(&banco).unwrap().is_none());
}

#[test]
fn lista_os_operadores_entra_com_a_senha_e_sai() {
    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        let mut dispositivo = Dispositivo {
            cofre: &cofre,
            token: &mut token,
        };

        let operadores = sessao::operadores(&banco, &mut dispositivo).await.unwrap();
        assert_eq!(operadores[0].nome, "Maria");

        let recusada =
            sessao::entrar(&banco, &mut dispositivo, &operadores[0].email, "errada").await;
        assert_eq!(recusada.err().unwrap().codigo, "credenciais_invalidas");
        let vazia = sessao::entrar(&banco, &mut dispositivo, &operadores[0].email, "").await;
        assert_eq!(vazia.err().unwrap().codigo, "senha_vazia");

        let aberta = sessao::entrar(&banco, &mut dispositivo, &operadores[0].email, "certa")
            .await
            .unwrap();
        assert_eq!(aberta.operador.operador.id, 7);
        sessao::sair(&banco, &mut dispositivo, &aberta)
            .await
            .unwrap();
    });
}

#[test]
fn desvincula_o_computador_e_permite_liberar_de_novo() {
    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        desvincular(
            &banco,
            &mut Dispositivo {
                cofre: &cofre,
                token: &mut token,
            },
        )
        .await
        .unwrap();

        assert!(estado(&banco).unwrap().is_none());
        assert!(cofre.ler().is_err());
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
    });
}

#[test]
fn sem_conexao_o_computador_continua_vinculado() {
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();
    let url = subir(Arc::new(Mutex::new(Servidor::default())));

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        // Porta sem ninguém ouvindo, como uma queda de rede.
        let mut vinculo = crate::ativacao::vinculo(&banco).unwrap();
        vinculo.url = "http://127.0.0.1:1".into();
        banco.gravar("vinculo", &vinculo).unwrap();

        let erro = desvincular(
            &banco,
            &mut Dispositivo {
                cofre: &cofre,
                token: &mut token,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(erro.codigo, "sem_conexao");
        assert!(estado(&banco).unwrap().is_some());
    });
}

#[test]
fn so_o_gerente_le_salva_e_consulta_as_configuracoes_do_pdv() {
    use crate::configuracao::{
        self, Caixa, Comprovante, ConfiguracaoPdv, ModoBusca, NotaPromissoria, Operacao,
        PoliticaNfce,
    };
    use crate::sessao::{entrar, exigir_gerente, opcoes};

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        let mut dispositivo = Dispositivo {
            cofre: &cofre,
            token: &mut token,
        };

        // Os valores iniciais vêm do GET /terminal, e o plano de contas fica para o gerente escolher.
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let inicial = configuracao::ler(&banco).unwrap();
        assert_eq!(inicial.centro_custo_id, Some(1));
        assert_eq!(inicial.plano_contas_id, None);
        assert_eq!(inicial.comprovante, Comprovante::Clique);
        assert_eq!(inicial.operacao.modo_busca, ModoBusca::Pesquisa);

        // Operador comum não passa do gate.
        let comum = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa")
            .await
            .unwrap();
        assert_eq!(
            exigir_gerente(Some(&comum)).err().unwrap().codigo,
            "sem_permissao"
        );
        assert_eq!(exigir_gerente(None).err().unwrap().codigo, "nao_logado");

        // Gerente consulta as listas e salva.
        let gerente = entrar(&banco, &mut dispositivo, "maria@loja.com", "gerente")
            .await
            .unwrap();
        exigir_gerente(Some(&gerente)).unwrap();
        let listas = opcoes(&banco, &mut dispositivo, &gerente).await.unwrap();
        assert_eq!(listas.planos_entrada[0].codigo, "1.1.01");

        let nova = ConfiguracaoPdv {
            centro_custo_id: Some(1),
            plano_contas_id: Some(40),
            comprovante: Comprovante::Automatica,
            nota_promissoria: NotaPromissoria::Desativado,
            nfce: PoliticaNfce::Automatica,
            caixa: Caixa {
                codigo: "principal".into(),
                nome: "Caixa 2".into(),
                centro_custo_id: None,
                serie_nfce: Some(2),
                numero_nfce: Some(15),
            },
            operacao: Operacao::default(),
        };
        configuracao::salvar(&banco, &nova).unwrap();
        assert_eq!(configuracao::ler(&banco).unwrap(), nova);

        // Uma configuração recusada não altera a que está salva.
        let invalida = ConfiguracaoPdv {
            plano_contas_id: None,
            ..nova.clone()
        };
        assert_eq!(
            configuracao::salvar(&banco, &invalida).unwrap_err().codigo,
            "configuracao_invalida"
        );
        assert_eq!(configuracao::ler(&banco).unwrap(), nova);
    });
}

fn nfce_do_servidor(pode_editar: bool) -> Value {
    json!({
        "modulo_ativo": true, "ativo": true, "serie": 1, "proximo_numero": 500, "csc_id": "1", "csc_preenchido": true,
        "csc_final": "1234", "ambiente": "homologacao", "token_configurado": true,
        "certificado": {"nome": null, "validade": null, "dias_restantes": null, "situacao": "desconhecida"},
        "politica": "nfc_perguntar", "simulado": true, "pronto": true, "pendencias": [], "pode_editar": pode_editar
    })
}

#[test]
fn le_e_altera_a_configuracao_da_nfce_so_com_conferencia_antes_da_rede() {
    use crate::nfce::{DadosDaConfiguracaoNfce, ler_configuracao, salvar_configuracao};
    use crate::sessao::entrar;

    let servidor = Arc::new(Mutex::new(Servidor { nfce: nfce_do_servidor(true), ..Servidor::default() }));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        let gerente = entrar(&banco, &mut dispositivo, "maria@loja.com", "gerente").await.unwrap();

        let atual = ler_configuracao(&banco, &mut dispositivo, &gerente).await.unwrap();
        assert_eq!((atual.serie, atual.proximo_numero), (Some(1), Some(500)));
        assert_eq!(atual.csc_final.as_deref(), Some("1234"));
        assert!(atual.simulado && atual.pronto);

        // Conferências que não precisam da rede
        let base = DadosDaConfiguracaoNfce { ativo: true, serie: Some(2), proximo_numero: Some(700), csc_id: Some("2".into()), csc: None };
        let recusa = |dados: DadosDaConfiguracaoNfce| dados.validar(&atual).unwrap_err();
        assert_eq!(recusa(DadosDaConfiguracaoNfce { serie: None, ..base.clone() }).mensagem, "Informe a série da NFC-e.");
        assert_eq!(recusa(DadosDaConfiguracaoNfce { serie: Some(1000), ..base.clone() }).codigo, "configuracao_invalida");
        assert_eq!(recusa(DadosDaConfiguracaoNfce { proximo_numero: None, ..base.clone() }).mensagem, "Informe o próximo número da NFC-e.");
        assert_eq!(recusa(DadosDaConfiguracaoNfce { csc_id: Some("  ".into()), ..base.clone() }).mensagem, "Informe o ID do CSC da NFC-e.");
        // Com o CSC já guardado, deixar em branco é manter. Sem CSC guardado, é obrigatório.
        base.validar(&atual).unwrap();
        let sem_csc = crate::api::ConfiguracaoNfce { csc_preenchido: false, ..atual.clone() };
        assert!(base.validar(&sem_csc).unwrap_err().mensagem.starts_with("Informe o CSC"));
        // Desligada, só o interruptor importa.
        DadosDaConfiguracaoNfce { ativo: false, serie: None, proximo_numero: None, csc_id: None, csc: None }.validar(&sem_csc).unwrap();

        // Salva e relê o que o servidor devolveu
        let salva = salvar_configuracao(&banco, &mut dispositivo, &gerente, &base).await.unwrap();
        assert_eq!((salva.serie, salva.proximo_numero), (Some(2), Some(700)));
        assert_eq!(salva.csc_final.as_deref(), Some("1234"));

        // A recusa do servidor chega como uma frase só, com a mensagem de cada campo
        let numero_baixo = DadosDaConfiguracaoNfce { proximo_numero: Some(1), ..base.clone() };
        let erro = salvar_configuracao(&banco, &mut dispositivo, &gerente, &numero_baixo).await.unwrap_err();
        assert_eq!(
            erro.mensagem,
            "O ID do CSC pode ter no máximo 10 caracteres. A última nota desta série já usou o número 20. Informe 21 ou mais."
        );

        // Sem permissão fiscal no servidor o terminal nem tenta alterar
        servidor.lock().unwrap().nfce = nfce_do_servidor(false);
        let erro = salvar_configuracao(&banco, &mut dispositivo, &gerente, &base).await.unwrap_err();
        assert_eq!(erro.codigo, "sem_permissao");
    });
}

fn nfce_autorizada() -> Value {
    json!({"sucesso": true, "message": "NFC-e emitida com sucesso.",
        "data": {"id": 31, "numero": 500, "serie": 1, "chave": "3".repeat(44), "contingencia": false, "reaproveitada": false, "imprimivel": true}})
}

fn situacao_da_nota(status: &str, contingencia: bool) -> Value {
    json!({"id": 31, "venda_id": 9, "numero": 500, "serie": 1, "chave": "3".repeat(44), "status": status,
        "contingencia": contingencia, "mensagem": null, "tem_danfe": true, "tem_xml": true})
}

#[test]
fn emite_a_nfce_guardando_o_andamento_e_sem_duplicar_a_nota() {
    use crate::nfce::{Situacao, cancelar, consultar, da_venda, emitir};
    use crate::sessao::entrar;

    let servidor = Arc::new(Mutex::new(Servidor {
        situacao_da_nota: situacao_da_nota("AUTORIZADO", false),
        ..Servidor::default()
    }));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap();

        // Venda que ainda não subiu: a emissão envia a fila antes de pedir a nota.
        let venda = crate::fila::enfileirar(&banco, "venda.registrar", 7, json!({"valor": 10})).unwrap();
        let nota = emitir(&banco, &mut dispositivo, &operador, &venda, Some("529.982.247-25"), Some(" cliente@exemplo.com "), None).await.unwrap();
        assert_eq!(nota.situacao, Situacao::Autorizada);
        assert_eq!((nota.numero, nota.serie, nota.nfce_id), (Some(500), Some(1), Some(31)));
        assert!(nota.imprimivel && nota.erros.is_empty() && nota.mensagem.is_none());
        assert_eq!(crate::fila::resumo(&banco).unwrap().pendentes, 0);
        {
            let servidor = servidor.lock().unwrap();
            assert_eq!(servidor.corpos_de_emissao[0], json!({"cpf": "52998224725", "email": "cliente@exemplo.com", "contingencia": false, "motivo_contingencia": null}));
        }

        // Repetir não chama o servidor: a nota já existe.
        let repetida = emitir(&banco, &mut dispositivo, &operador, &venda, None, None, None).await.unwrap();
        assert_eq!(repetida, nota);
        assert_eq!(servidor.lock().unwrap().chamadas_de_emissao, 1);
        assert_eq!(da_venda(&banco, &venda).unwrap().unwrap(), nota);

        // Consulta e cancelamento
        assert_eq!(consultar(&banco, &mut dispositivo, &operador, &venda).await.unwrap().situacao, Situacao::Autorizada);
        let curta = cancelar(&banco, &mut dispositivo, &operador, &venda, "curta").await.unwrap_err();
        assert_eq!(curta.codigo, "justificativa_invalida");
        let cancelada = cancelar(&banco, &mut dispositivo, &operador, &venda, "Cliente desistiu da compra").await.unwrap();
        assert_eq!(cancelada.situacao, Situacao::Cancelada);
        assert_eq!(da_venda(&banco, &venda).unwrap().unwrap().situacao, Situacao::Cancelada);
    });
}

#[test]
fn trata_cada_desfecho_da_emissao_com_mensagem_de_balcao() {
    use crate::nfce::{Situacao, consultar, emitir};
    use crate::sessao::entrar;

    let servidor = Arc::new(Mutex::new(Servidor {
        situacao_da_nota: situacao_da_nota("AUTORIZADO", false),
        ..Servidor::default()
    }));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap();
        let nova_venda = || crate::fila::enfileirar(&banco, "venda.registrar", 7, json!({"valor": 10})).unwrap();

        // CPF inválido nem sai do computador
        let venda = nova_venda();
        let erro = emitir(&banco, &mut dispositivo, &operador, &venda, Some("111.111.111-11"), None, None).await.unwrap_err();
        assert_eq!(erro.codigo, "documento_invalido");
        let erro = emitir(&banco, &mut dispositivo, &operador, &venda, None, Some("sem-arroba"), None).await.unwrap_err();
        assert_eq!(erro.codigo, "email_invalido");
        assert_eq!(servidor.lock().unwrap().chamadas_de_emissao, 0);

        // Recusa do emissor: a nota fica rejeitada com o motivo, e uma nova tentativa pode autorizar
        servidor.lock().unwrap().emissoes = vec![
            (422, json!({"sucesso": false, "codigo": "nfce_cadastro_do_produto", "message": "Há produto com cadastro fiscal incompleto nesta venda.",
                "errors": [["O produto Café não possui um código NCM."], "Outro problema"]})),
            (200, nfce_autorizada()),
        ];
        let rejeitada = emitir(&banco, &mut dispositivo, &operador, &venda, None, None, None).await.unwrap();
        assert_eq!(rejeitada.situacao, Situacao::Rejeitada);
        assert_eq!(rejeitada.codigo.as_deref(), Some("nfce_cadastro_do_produto"));
        assert_eq!(rejeitada.erros, vec!["O produto Café não possui um código NCM.".to_string(), "Outro problema".to_string()]);
        let autorizada = emitir(&banco, &mut dispositivo, &operador, &venda, None, None, None).await.unwrap();
        assert_eq!((autorizada.situacao, autorizada.tentativas), (Situacao::Autorizada, 2));
        assert!(autorizada.erros.is_empty() && autorizada.codigo.is_none());

        // SEFAZ fora: sai em contingência e o servidor transmite depois; a consulta acompanha
        let venda = nova_venda();
        servidor.lock().unwrap().emissoes = vec![(
            200,
            json!({"sucesso": true, "message": "x", "data": {"id": 31, "numero": 501, "serie": 1, "chave": "4".repeat(44), "contingencia": true, "reaproveitada": false, "imprimivel": true}}),
        )];
        let contingencia = emitir(&banco, &mut dispositivo, &operador, &venda, None, None, None).await.unwrap();
        assert_eq!(contingencia.situacao, Situacao::Contingencia);
        assert!(contingencia.mensagem.unwrap().contains("contingência"));
        servidor.lock().unwrap().situacao_da_nota = situacao_da_nota("EM PROCESSAMENTO", true);
        assert_eq!(consultar(&banco, &mut dispositivo, &operador, &venda).await.unwrap().situacao, Situacao::Contingencia);
        servidor.lock().unwrap().situacao_da_nota = situacao_da_nota("AUTORIZADO", false);
        assert_eq!(consultar(&banco, &mut dispositivo, &operador, &venda).await.unwrap().situacao, Situacao::Autorizada);

        // Resultado incerto: nada de tentar por outro caminho; fica marcada para o gerente
        let venda = nova_venda();
        servidor.lock().unwrap().emissoes = vec![(409, json!({"codigo": "nfce_resultado_incerto", "message": "x"}))];
        let erro = emitir(&banco, &mut dispositivo, &operador, &venda, None, None, None).await.unwrap_err();
        assert_eq!(erro.codigo, "nfce_resultado_incerto");
        assert!(erro.mensagem.contains("Chame o gerente"));
        let guardada = crate::nfce::da_venda(&banco, &venda).unwrap().unwrap();
        assert_eq!(guardada.situacao, Situacao::Incerta);

        // Bloqueios do servidor deixam a nota pendente, com a orientação
        let venda = nova_venda();
        servidor.lock().unwrap().emissoes = vec![(409, json!({"codigo": "nfce_desativada", "message": "A emissão de NFC-e está desativada nas configurações."}))];
        let erro = emitir(&banco, &mut dispositivo, &operador, &venda, None, None, None).await.unwrap_err();
        assert_eq!(erro.codigo, "nfce_desativada");
        assert_eq!(crate::nfce::da_venda(&banco, &venda).unwrap().unwrap().situacao, Situacao::Pendente);

        // Venda que não existe neste computador
        let erro = emitir(&banco, &mut dispositivo, &operador, "inexistente", None, None, None).await.unwrap_err();
        assert_eq!(erro.codigo, "venda_desconhecida");
    });
}

#[test]
fn central_de_pendencias_lista_o_que_nao_saiu_e_reenvia_so_o_que_pode() {
    use crate::nfce::{Motivo, Situacao, da_venda, emitir, pendencias, reenviar_pendentes};
    use crate::sessao::entrar;

    let servidor = Arc::new(Mutex::new(Servidor { situacao_da_nota: situacao_da_nota("AUTORIZADO", false), ..Servidor::default() }));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap();
        let nova_venda = |valor: &str| crate::fila::enfileirar(&banco, "venda.registrar", 7, json!({"valor": valor})).unwrap();

        assert!(pendencias(&banco).unwrap().is_empty());

        // 1) rejeitada pela SEFAZ, 2) resultado incerto, 3) bloqueio do servidor (não saiu)
        let rejeitada = nova_venda("10.00");
        let incerta = nova_venda("20.00");
        let nao_saiu = nova_venda("30.00");
        servidor.lock().unwrap().emissoes = vec![
            (422, json!({"sucesso": false, "codigo": "nfce_cadastro_do_produto", "message": "Cadastro incompleto.", "errors": ["Sem NCM."]})),
            (409, json!({"codigo": "nfce_resultado_incerto", "message": "x"})),
            (409, json!({"codigo": "nfce_desativada", "message": "Desativada."})),
        ];
        emitir(&banco, &mut dispositivo, &operador, &rejeitada, Some("529.982.247-25"), None, None).await.unwrap();
        emitir(&banco, &mut dispositivo, &operador, &incerta, None, None, None).await.unwrap_err();
        emitir(&banco, &mut dispositivo, &operador, &nao_saiu, None, Some("a@b.com"), None).await.unwrap_err();

        // 4) emissão interrompida: gravada como "emitindo" há mais de 2 minutos; uma recente não conta
        let interrompida = nova_venda("40.00");
        let recente = nova_venda("50.00");
        for (venda, quando) in [(&interrompida, "2020-01-01T10:00:00-03:00"), (&recente, "2999-01-01T10:00:00-03:00")] {
            banco
                .com(|c| c.execute("INSERT INTO nfce (venda, situacao, atualizado_em) VALUES (?1, 'emitindo', ?2)", rusqlite::params![venda, quando]))
                .unwrap();
        }

        let lista = pendencias(&banco).unwrap();
        let motivo = |venda: &str| lista.iter().find(|p| p.venda == venda).map(|p| (p.motivo, p.pode_tentar_de_novo));
        assert_eq!(lista.len(), 4);
        assert_eq!(motivo(&rejeitada), Some((Motivo::Rejeitada, true)));
        assert_eq!(motivo(&incerta), Some((Motivo::Incerta, false)));
        assert_eq!(motivo(&nao_saiu), Some((Motivo::NaoSaiu, true)));
        assert_eq!(motivo(&interrompida), Some((Motivo::Interrompida, true)));
        assert_eq!(motivo(&recente), None);
        let da_rejeitada = lista.iter().find(|p| p.venda == rejeitada).unwrap();
        assert_eq!((da_rejeitada.total.as_str(), da_rejeitada.erros.clone()), ("10.00", vec!["Sem NCM.".to_string()]));
        assert_eq!(da_rejeitada.cpf.as_deref(), Some("52998224725"));

        // Reenvio em massa: só "não saiu" e "interrompida", com o e-mail guardado; rejeitada e incerta ficam
        servidor.lock().unwrap().emissoes.clear();
        let antes = servidor.lock().unwrap().chamadas_de_emissao;
        let (resultado, emitidas) = reenviar_pendentes(&banco, &mut dispositivo, &operador).await.unwrap();
        assert_eq!((resultado.tentadas, resultado.emitidas, resultado.rejeitadas, resultado.falharam), (2, 2, 0, 0));
        assert_eq!(emitidas.len(), 2);
        assert_eq!(servidor.lock().unwrap().chamadas_de_emissao - antes, 2);
        assert_eq!(servidor.lock().unwrap().corpos_de_emissao[4]["email"], json!("a@b.com"));
        assert_eq!(da_venda(&banco, &nao_saiu).unwrap().unwrap().situacao, Situacao::Autorizada);
        let restantes: Vec<_> = pendencias(&banco).unwrap().into_iter().map(|p| p.motivo).collect();
        assert_eq!(restantes, vec![Motivo::Rejeitada, Motivo::Incerta]);

        // Nada a tentar: não chama o servidor
        let (vazio, _) = reenviar_pendentes(&banco, &mut dispositivo, &operador).await.unwrap();
        assert_eq!(vazio.tentadas, 0);
        assert_eq!(vazio.mensagem, "Nenhuma NFC-e para tentar de novo.");
    });
}

#[test]
fn venda_com_nfce_autorizada_so_cancela_depois_da_nota_e_sem_deixar_a_nota_cancelada_por_nada() {
    use crate::{
        caixa, cancelamento, catalogo,
        nfce::{self, Situacao},
        sessao::entrar,
        venda::{self, Alcada, EntradaDeVenda, ItemDeEntrada, PagamentoDeEntrada},
    };

    let servidor = Arc::new(Mutex::new(Servidor { situacao_da_nota: situacao_da_nota("AUTORIZADO", false), ..Servidor::default() }));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();
    let pasta = std::env::temp_dir().join(format!("pdv-cancela-{}", std::process::id()));
    let venda_de = || EntradaDeVenda {
        itens: vec![ItemDeEntrada { id: 12, quantidade: "2".into(), valor_unitario: None, desconto: None }],
        pagamentos: vec![PagamentoDeEntrada { forma_id: 3, condicao_id: 8, valor: "91,80".into(), primeiro_vencimento: None, periodicidade: None }],
        valor_entregue: None,
        desconto: None,
        vendedor_id: None,
        observacao: None,
        cliente: None,
    };

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let aberta = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap();
        let operador = aberta.operador.operador.clone();
        catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        caixa::abrir(&banco, &operador, "50", None).unwrap();

        let com_nota = venda::registrar(&banco, &operador, &Alcada::default(), &venda_de()).unwrap().operacao_id;
        let mal_conferida = venda::registrar(&banco, &operador, &Alcada::default(), &venda_de()).unwrap().operacao_id;
        let sem_nota = venda::registrar(&banco, &operador, &Alcada::default(), &venda_de()).unwrap().operacao_id;
        let codigo = |r: Resultado<()>| r.err().unwrap().codigo;
        let cancelar = |venda: &str, motivo: &str| cancelamento::cancelar(&banco, &operador, true, true, venda, motivo);

        nfce::emitir(&banco, &mut dispositivo, &aberta, &com_nota, None, None, None).await.unwrap();
        // Sem pedir para cancelar a nota, a venda não anda: o servidor a recusaria.
        assert_eq!(codigo(cancelar(&com_nota, "desistiu da compra")), "nfce_em_vigor");

        // Regra da venda que já falha de antemão não cancela a nota: motivo em branco e venda de outro caixa.
        macro_rules! tentar {
            ($venda:expr, $motivo:expr) => {
                cancelamento::cancelar_com_nota(&banco, &mut dispositivo, &aberta, &pasta, &operador, true, true, $venda, $motivo, true).await
            };
        }
        assert_eq!(codigo(tentar!(&com_nota, "  ")), "motivo_obrigatorio");
        assert_eq!(codigo(tentar!("inexistente", "desistiu da compra")), "venda_inexistente");
        assert_eq!(nfce::da_venda(&banco, &com_nota).unwrap().unwrap().situacao, Situacao::Autorizada);

        // Justificativa curta demais para a SEFAZ: nada acontece, nem com a nota nem com a venda.
        assert_eq!(codigo(tentar!(&com_nota, "troca")), "justificativa_invalida");
        assert_eq!(nfce::da_venda(&banco, &com_nota).unwrap().unwrap().situacao, Situacao::Autorizada);
        assert!(!cancelamento::listar(&banco, &operador, true, true).unwrap().iter().any(|v| v.cancelada));

        // Cancela a nota e depois a venda.
        tentar!(&com_nota, "Cliente desistiu da compra").unwrap();
        assert_eq!(nfce::da_venda(&banco, &com_nota).unwrap().unwrap().situacao, Situacao::Cancelada);
        let lista = cancelamento::listar(&banco, &operador, true, true).unwrap();
        assert!(lista.iter().find(|v| v.operacao_id == com_nota).unwrap().cancelada);

        // Contingência e resultado incerto pedem espera ou o gerente; nota rejeitada ou venda sem nota seguem direto.
        for (situacao, esperado) in [(Situacao::Contingencia, "nfce_em_contingencia"), (Situacao::Incerta, "nfce_resultado_incerto"), (Situacao::Emitindo, "nfce_em_andamento")] {
            banco
                .com(|c| c.execute("INSERT OR REPLACE INTO nfce (venda, situacao, atualizado_em) VALUES (?1, ?2, '2026-12-22T10:00:00-03:00')", rusqlite::params![mal_conferida, format!("{situacao:?}").to_lowercase()]))
                .unwrap();
            assert_eq!(codigo(cancelar(&mal_conferida, "desistiu da compra")), esperado);
        }
        banco.com(|c| c.execute("UPDATE nfce SET situacao = 'rejeitada' WHERE venda = ?1", [&mal_conferida])).unwrap();
        cancelar(&mal_conferida, "desistiu da compra").unwrap();
        cancelar(&sem_nota, "desistiu da compra").unwrap();
    });
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn com_nota_automatica_a_venda_sem_tentativa_vira_pendencia_e_sai_no_reenvio() {
    use crate::configuracao::{self, PoliticaNfce};
    use crate::nfce::{Motivo, Situacao, da_venda, pendencias, reenviar_pendentes};
    use crate::sessao::entrar;

    let servidor = Arc::new(Mutex::new(Servidor { situacao_da_nota: situacao_da_nota("AUTORIZADO", false), ..Servidor::default() }));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap();
        let nova_venda = |valor: &str, quando: &str| {
            let id = crate::fila::enfileirar(&banco, "venda.registrar", 7, json!({"valor": valor})).unwrap();
            banco.com(|c| c.execute("UPDATE fila SET operacao = json_set(operacao, '$.ocorrido_em', ?2) WHERE id = ?1", rusqlite::params![id, quando])).unwrap();
            id
        };
        let antiga = nova_venda("10.00", "2020-01-01T10:00:00-03:00");
        let cancelada = nova_venda("20.00", "2020-01-01T11:00:00-03:00");
        let recente = nova_venda("30.00", "2999-01-01T10:00:00-03:00");
        crate::fila::enfileirar(&banco, "venda.cancelar", 7, json!({"venda": cancelada, "motivo": "troca"})).unwrap();

        // Política "perguntar": quem não pediu nota não deve nota; nada a listar.
        let mut configuracao = configuracao::ler(&banco).unwrap();
        configuracao.nfce = PoliticaNfce::Perguntar;
        banco.gravar(configuracao::CHAVE, &configuracao).unwrap();
        assert!(pendencias(&banco).unwrap().is_empty());

        // Política "automática": toda venda sem tentativa, com mais de 2 minutos e não cancelada, está devendo a nota.
        configuracao.nfce = PoliticaNfce::Automatica;
        banco.gravar(configuracao::CHAVE, &configuracao).unwrap();
        let lista = pendencias(&banco).unwrap();
        assert_eq!(lista.iter().map(|p| (p.venda.clone(), p.motivo, p.total.clone())).collect::<Vec<_>>(), [(antiga.clone(), Motivo::SemNota, "10.00".to_string())]);
        assert!(lista[0].horas > 24 * 365 && lista[0].pode_tentar_de_novo && lista[0].tentativas == 0);
        assert!(!lista.iter().any(|p| p.venda == recente));

        // O reenvio emite a nota e a pendência some; a venda recente segue fora.
        let (resultado, emitidas) = reenviar_pendentes(&banco, &mut dispositivo, &operador).await.unwrap();
        assert_eq!((resultado.tentadas, resultado.emitidas), (1, 1));
        assert_eq!(emitidas, vec![antiga.clone()]);
        assert_eq!(da_venda(&banco, &antiga).unwrap().unwrap().situacao, Situacao::Autorizada);
        assert!(pendencias(&banco).unwrap().is_empty());
    });
}

#[test]
fn avisa_dos_produtos_sem_cadastro_fiscal_e_lembra_a_ultima_lista_sem_rede() {
    use crate::configuracao::{self, PoliticaNfce};
    use crate::nfce::produtos_incompletos;
    use crate::sessao::entrar;

    let servidor = Arc::new(Mutex::new(Servidor {
        incompletos: json!({"verificados": 40, "produtos": [{"id": 12, "nome": "Café", "problemas": ["Sem código NCM."]}]}),
        ..Servidor::default()
    }));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap();

        let mut configuracao = configuracao::ler(&banco).unwrap();
        configuracao.nfce = PoliticaNfce::Perguntar;
        banco.gravar(configuracao::CHAVE, &configuracao).unwrap();
        let lista = produtos_incompletos(&banco, &mut dispositivo, &operador).await.unwrap();
        assert_eq!((lista.len(), lista[0].id, lista[0].problemas.clone()), (1, 12, vec!["Sem código NCM.".to_string()]));

        // O servidor falha: o aviso nunca atrapalha, vale a última lista.
        servidor.lock().unwrap().incompletos = Value::Null;
        assert_eq!(produtos_incompletos(&banco, &mut dispositivo, &operador).await.unwrap(), lista);

        // Política "sem NFC-e": não há o que avisar.
        configuracao.nfce = PoliticaNfce::Nao;
        banco.gravar(configuracao::CHAVE, &configuracao).unwrap();
        assert!(produtos_incompletos(&banco, &mut dispositivo, &operador).await.unwrap().is_empty());
    });
}

#[test]
fn guarda_o_danfe_e_o_xml_no_computador_e_reabre_sem_baixar_de_novo() {
    use crate::nfce::{danfe_em_disco, emitir, guardar_arquivos};
    use crate::sessao::entrar;

    let servidor = Arc::new(Mutex::new(Servidor {
        situacao_da_nota: situacao_da_nota("AUTORIZADO", false),
        ..Servidor::default()
    }));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();
    let pasta = std::env::temp_dir().join(format!("pdv-danfe-{}-{}", std::process::id(), url.len() + servidor.as_ref() as *const _ as usize % 1000));
    let _ = std::fs::remove_dir_all(&pasta);

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap();
        let venda = crate::fila::enfileirar(&banco, "venda.registrar", 7, json!({"valor": 10})).unwrap();

        // Antes de a nota existir não há o que imprimir
        assert_eq!(danfe_em_disco(&banco, &mut dispositivo, &operador, &pasta, &venda).await.unwrap_err().codigo, "nfce_inexistente");

        emitir(&banco, &mut dispositivo, &operador, &venda, None, None, None).await.unwrap();
        guardar_arquivos(&banco, &mut dispositivo, &operador, &pasta, &venda).await;
        let chave = "3".repeat(44);
        let pdf = pasta.join("nfce").join(format!("{chave}.pdf"));
        assert_eq!(std::fs::read(&pdf).unwrap(), b"%PDF-1.4 danfe de teste");
        assert!(std::fs::read_to_string(pasta.join("nfce").join(format!("{chave}.xml"))).unwrap().contains("nfeProc"));
        assert_eq!(servidor.lock().unwrap().downloads_do_danfe, 1);

        // Reimprimir usa a cópia do computador
        assert_eq!(danfe_em_disco(&banco, &mut dispositivo, &operador, &pasta, &venda).await.unwrap(), pdf);
        assert_eq!(servidor.lock().unwrap().downloads_do_danfe, 1);
        assert!(std::fs::read_dir(pasta.join("nfce")).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));
    });
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn emite_em_contingencia_a_pedido_e_transmite_todas_as_notas_da_empresa() {
    use crate::nfce::{Situacao, consultar_da_contingencia, da_venda, emitir, situacao_da_contingencia, transmitir_contingencia};
    use crate::sessao::entrar;

    let servidor = Arc::new(Mutex::new(Servidor {
        contingencia: json!({"quantidade": 2, "horas_da_mais_antiga": 21, "urgente": true,
            "notas": [{"id": 31, "numero": 500, "serie": 1, "valor": 12.5, "horas": 21}, {"id": 32, "numero": 501, "serie": 1, "valor": null, "horas": 2}]}),
        situacao_da_nota: situacao_da_nota("EM PROCESSAMENTO", true),
        emissoes: vec![(
            200,
            json!({"sucesso": true, "message": "x", "data": {"id": 31, "numero": 500, "serie": 1, "chave": "3".repeat(44), "contingencia": true, "reaproveitada": false, "imprimivel": true}}),
        )],
        ..Servidor::default()
    }));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap();
        let venda = crate::fila::enfileirar(&banco, "venda.registrar", 7, json!({"valor": 10})).unwrap();

        // Motivo da contingência pedida à mão: de 15 a 255 caracteres, conferido antes da rede
        let erro = emitir(&banco, &mut dispositivo, &operador, &venda, None, None, Some("curto")).await.unwrap_err();
        assert_eq!(erro.codigo, "motivo_invalido");
        assert_eq!(servidor.lock().unwrap().chamadas_de_emissao, 0);

        let nota = emitir(&banco, &mut dispositivo, &operador, &venda, None, None, Some("  Emissor sem resposta por mais de 20 segundos ")).await.unwrap();
        assert_eq!(nota.situacao, Situacao::Contingencia);
        assert_eq!(
            servidor.lock().unwrap().corpos_de_emissao[0],
            json!({"cpf": null, "email": null, "contingencia": true, "motivo_contingencia": "Emissor sem resposta por mais de 20 segundos"})
        );

        // A faixa de aviso: quantas, há quanto tempo, se é urgente
        let situacao = situacao_da_contingencia(&banco, &mut dispositivo, &operador).await.unwrap();
        assert_eq!((situacao.quantidade, situacao.horas_da_mais_antiga, situacao.urgente), (2, 21, true));
        assert_eq!(situacao.notas[1].valor, None);

        // Transmitir todas: o resumo vem do servidor e a nota deste computador acompanha
        let resultado = transmitir_contingencia(&banco, &mut dispositivo, &operador).await.unwrap();
        assert_eq!((resultado.autorizadas, resultado.aguardando, resultado.situacao.quantidade), (1, 1, 0));
        assert_eq!(da_venda(&banco, &venda).unwrap().unwrap().situacao, Situacao::Autorizada);

        let consulta = consultar_da_contingencia(&banco, &mut dispositivo, &operador, 31).await.unwrap();
        assert!(consulta.ok && consulta.status == "AUTORIZADO");
    });
}

#[test]
fn abre_o_caixa_uma_vez_e_o_envio_confirma_o_id_do_servidor() {
    use crate::{caixa, fila, sessao::entrar};

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        let mut dispositivo = Dispositivo {
            cofre: &cofre,
            token: &mut token,
        };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let maria = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa")
            .await
            .unwrap();
        let operador = maria.operador.operador.clone();

        assert_eq!(
            caixa::abrir(&banco, &operador, "-1", None)
                .err()
                .unwrap()
                .codigo,
            "valor_invalido"
        );
        assert_eq!(
            caixa::abrir(&banco, &operador, "1,234", None)
                .err()
                .unwrap()
                .codigo,
            "valor_invalido"
        );

        let aberto = caixa::abrir(&banco, &operador, "50,5", None).unwrap();
        assert_eq!(aberto.valor_abertura, "50.50");
        assert_eq!(aberto.servidor_caixa_id, None);
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 1);

        // A sessão vai embora (o operador deslogou), mas o caixa continua aberto para quem entrar depois.
        drop(maria);
        assert_eq!(
            caixa::abrir(&banco, &operador, "10", None)
                .err()
                .unwrap()
                .codigo,
            "caixa_ja_aberto"
        );
        assert_eq!(
            caixa::atual(&banco).unwrap().unwrap().operacao_id,
            aberto.operacao_id
        );

        fila::enviar(&banco, &mut dispositivo).await.unwrap();
        let confirmado = caixa::atual(&banco).unwrap().unwrap();
        assert_eq!(confirmado.servidor_caixa_id, Some(99));
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 0);
    });
}

#[test]
fn com_turnos_ligados_o_turno_precisa_existir() {
    use crate::{
        api::Pessoa,
        caixa,
        configuracao::{
            self, Caixa, Comprovante, ConfiguracaoPdv, NotaPromissoria, Operacao, PoliticaNfce,
        },
    };

    let banco = Banco::em_memoria().unwrap();
    let operacao = Operacao {
        turnos_habilitados: true,
        ..Operacao::default()
    };
    configuracao::salvar(
        &banco,
        &ConfiguracaoPdv {
            centro_custo_id: Some(1),
            plano_contas_id: Some(40),
            comprovante: Comprovante::Desativado,
            nota_promissoria: NotaPromissoria::Desativado,
            nfce: PoliticaNfce::Nao,
            caixa: Caixa {
                codigo: "principal".into(),
                nome: "Caixa 1".into(),
                centro_custo_id: None,
                serie_nfce: None,
                numero_nfce: None,
            },
            operacao,
        },
    )
    .unwrap();
    let operador = Pessoa {
        id: 7,
        nome: "Maria".into(),
    };

    assert_eq!(
        caixa::abrir(&banco, &operador, "50", None)
            .err()
            .unwrap()
            .codigo,
        "turno_invalido"
    );
    assert_eq!(
        caixa::abrir(&banco, &operador, "50", Some("Noite"))
            .err()
            .unwrap()
            .codigo,
        "turno_invalido"
    );
    let aberto = caixa::abrir(&banco, &operador, "50", Some("Manhã")).unwrap();
    assert_eq!(aberto.turno.as_deref(), Some("Manhã"));
}

#[test]
fn baixa_o_catalogo_por_paginas_e_recomeca_quando_o_cursor_expira() {
    use crate::catalogo;

    let servidor = Arc::new(Mutex::new(Servidor::default()));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        let mut dispositivo = Dispositivo {
            cofre: &cofre,
            token: &mut token,
        };
        atualizar(&banco, &mut dispositivo).await.unwrap();

        assert!(!catalogo::situacao(&banco).unwrap().baixado);

        // Duas páginas: a segunda remove o vaso (id 31) e acrescenta uma vendedora.
        let situacao = catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        assert!(situacao.baixado);
        assert_eq!(
            (situacao.produtos, situacao.formas_pagamento, situacao.vendedores),
            (1, 4, 1)
        );

        // O servidor perde o cursor: o computador apaga o catálogo e baixa tudo de novo.
        servidor.lock().unwrap().expirar_cursor = true;
        let refeito = catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        assert!(!servidor.lock().unwrap().expirar_cursor);
        assert_eq!(
            (refeito.produtos, refeito.formas_pagamento, refeito.vendedores),
            (1, 4, 1)
        );
    });
}

#[test]
fn vende_em_dinheiro_refazendo_as_contas_e_enfileirando_no_formato_do_servidor() {
    use crate::{
        caixa, catalogo, fila,
        sessao::entrar,
        venda::{self, Alcada, EntradaDeVenda, ItemDeEntrada, PagamentoDeEntrada},
    };

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    let item = |id, quantidade: &str| ItemDeEntrada { id, quantidade: quantidade.into(), valor_unitario: None, desconto: None };
    // Uma forma só: dinheiro, cobrindo `valor` dos itens.
    let entrada = |itens, valor: &str, entregue: &str| EntradaDeVenda {
        itens,
        pagamentos: vec![PagamentoDeEntrada { forma_id: 3, condicao_id: 8, valor: valor.into(), primeiro_vencimento: None, periodicidade: None }],
        valor_entregue: Some(entregue.into()),
        desconto: None,
        vendedor_id: None,
        observacao: None,
        cliente: None,
    };

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let maria = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap();
        let operador = maria.operador.operador.clone();

        // A busca acha por código de barras, por código e por parte do nome (sem diferenciar maiúsculas).
        catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        for termo in ["7896603440960", "1001", "COPOS", " copo "] {
            let achados = venda::buscar(&banco, termo).unwrap();
            assert_eq!(achados.len(), 1, "{termo}");
            assert_eq!(achados[0].id, 12);
        }
        assert!(venda::buscar(&banco, "%").unwrap().is_empty());

        // O saldo vem em páginas, só informa e fica ao lado do produto na busca.
        assert_eq!(venda::buscar(&banco, "1001").unwrap()[0].saldo, None);
        assert_eq!(catalogo::sincronizar_saldos(&banco, &mut dispositivo).await.unwrap(), 2);
        assert_eq!(venda::buscar(&banco, "1001").unwrap()[0].saldo.as_deref(), Some("19.00000"));
        assert!(venda::buscar(&banco, "  ").unwrap().is_empty());

        let erro = |resultado: Resultado<venda::VendaRegistrada>| resultado.err().unwrap().codigo;
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &entrada(vec![item(12, "1")], "45,90", "50"))), "caixa_fechado");

        caixa::abrir(&banco, &operador, "50", None).unwrap();
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &entrada(vec![], "1", "50"))), "carrinho_vazio");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &entrada(vec![item(99, "1")], "1", "50"))), "produto_inexistente");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &entrada(vec![item(12, "1,5")], "1", "100"))), "quantidade_fracionada");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &entrada(vec![item(12, "0")], "1", "100"))), "quantidade_invalida");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &entrada(vec![item(12, "1"), item(12, "1")], "1", "100"))), "item_repetido");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &entrada(vec![item(12, "2")], "91,80", "91,79"))), "valor_insuficiente");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &entrada(vec![item(12, "2")], "91,80", "abc"))), "valor_invalido");
        let com_preco = ItemDeEntrada { id: 12, quantidade: "1".into(), valor_unitario: Some("1,00".into()), desconto: None };
        // O padrão permite alterar o preço, então um preço informado vale.
        assert!(venda::registrar(&banco, &operador, &Alcada::default(), &entrada(vec![com_preco], "1", "1")).is_ok());
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 2);

        // Duas unidades a 45,90 = 91,80, pagas com 100: troco de 8,20.
        let recibo = venda::registrar(&banco, &operador, &Alcada::default(), &entrada(vec![item(12, "2")], "91,80", "100")).unwrap();
        assert_eq!((recibo.total.as_str(), recibo.entregue.as_deref(), recibo.troco.as_deref()), ("91.80", Some("100.00"), Some("8.20")));
        assert_eq!(recibo.numero_local, 3);

        let operacao: Value = {
            let texto: String = banco
                .com(|c| c.query_row("SELECT operacao FROM fila WHERE id = ?1", [&recibo.operacao_id], |l| l.get(0)))
                .unwrap();
            serde_json::from_str(&texto).unwrap()
        };
        let caixa_id = caixa::atual(&banco).unwrap().unwrap().operacao_id;
        assert_eq!(operacao["tipo"], "venda.registrar");
        assert_eq!(operacao["caixa"], caixa_id.as_str());
        assert_eq!(operacao["depende_de"], json!([caixa_id]));
        assert_eq!(operacao["catalogo_cursor"], "2-9");
        let dados = &operacao["dados"];
        assert_eq!((dados["valor"].as_str(), dados["valor_bruto"].as_str(), dados["valor_entregue"].as_str()), (Some("91.80"), Some("91.80"), Some("100.00")));
        assert_eq!(dados["itens"][0]["valor_unitario"], "45.90000");
        assert_eq!(dados["itens"][0]["quantidade"], "2.000");
        assert_eq!(dados["itens"][0]["subtotal"], "91.80");
        let pagamento = &dados["pagamentos"][0];
        assert_eq!((pagamento["forma_pagamento_id"].as_i64(), pagamento["parcelamento_id"].as_i64()), (Some(3), Some(8)));
        assert_eq!(pagamento["valor_total"], "91.80");
        assert_eq!(pagamento["parcelas"][0]["status"], "QUITADO");
        assert_eq!(pagamento["parcelas"][0]["valor_pago"], "91.80");

        // Abertura, a venda com preço informado e esta: tudo sai em ordem e sem pendência.
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 3);
        fila::enviar(&banco, &mut dispositivo).await.unwrap();
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 0);
    });
}

#[test]
fn combina_formas_de_pagamento_com_acrescimo_taxa_parcelas_em_aberto_e_troco_so_do_dinheiro() {
    use chrono::{Local, Months};

    use crate::{
        caixa, catalogo, fila,
        sessao::entrar,
        venda::{self, Alcada, EntradaDeVenda, ItemDeEntrada, PagamentoDeEntrada},
    };

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    let pagamento = |forma_id, condicao_id, valor: &str| PagamentoDeEntrada { forma_id, condicao_id, valor: valor.into(), primeiro_vencimento: None, periodicidade: None };
    let venda_de = |pagamentos, entregue: Option<&str>| EntradaDeVenda {
        itens: vec![ItemDeEntrada { id: 12, quantidade: "2".into(), valor_unitario: None, desconto: None }], // 91,80
        pagamentos,
        valor_entregue: entregue.map(str::to_string),
        desconto: None,
        vendedor_id: None,
        observacao: None,
        cliente: None,
    };
    let erro = |resultado: Resultado<venda::VendaRegistrada>| resultado.err().unwrap().codigo;

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap().operador.operador.clone();
        catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        caixa::abrir(&banco, &operador, "50", None).unwrap();

        // Boleto (e o crediário, do mesmo tipo) entra; a forma somente à vista (Pix) perde a condição parcelada.
        let formas = venda::formas(&banco).unwrap();
        assert_eq!(formas.iter().map(|f| f.id).collect::<Vec<_>>(), [3, 4, 5, 6]);
        let condicoes = |id: i64| formas.iter().find(|f| f.id == id).unwrap().condicoes.iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!((condicoes(4), condicoes(5)), (vec![11, 12], vec![13]));

        // Os valores das formas precisam cobrir os itens, e cada uma precisa existir.
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(vec![], None))), "sem_pagamento");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(vec![pagamento(3, 8, "50")], Some("50")))), "pagamento_nao_fecha");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(vec![pagamento(3, 8, "100")], Some("100")))), "pagamento_nao_fecha");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(vec![pagamento(99, 14, "91,80")], None))), "forma_indisponivel");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(vec![pagamento(5, 15, "91,80")], None))), "condicao_indisponivel");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(vec![pagamento(5, 13, "0")], None))), "valor_invalido");

        // 31,80 em dinheiro (entregues 50), 20,00 no crédito à vista e 40,00 em 3x com 10% de acréscimo.
        let combinada = venda_de(vec![pagamento(3, 8, "31,80"), pagamento(4, 11, "20"), pagamento(4, 12, "40")], Some("50"));
        let previa = venda::previa(&banco, &Alcada::default(), &combinada).unwrap();
        assert_eq!(
            (previa.total_itens.as_str(), previa.acrescimos.as_str(), previa.total.as_str(), previa.restante.as_str()),
            ("91.80", "4.00", "95.80", "0.00")
        );
        assert_eq!((previa.dinheiro.as_str(), previa.a_prazo.as_str()), ("31.80", "44.00"));
        // A prévia traz as parcelas que vão ser gravadas, por forma.
        assert_eq!(previa.pagamentos.len(), 3);
        assert_eq!(previa.pagamentos[2].parcelas_detalhe.iter().map(|p| p.valor.as_str()).collect::<Vec<_>>(), ["14.66", "14.66", "14.68"]);
        // O operador escolhe só o 1º vencimento e o intervalo; à vista os dois são ignorados.
        let parcelado = |data: &str, periodicidade: &str| PagamentoDeEntrada {
            primeiro_vencimento: Some(data.into()),
            periodicidade: Some(periodicidade.into()),
            ..pagamento(4, 12, "91,80")
        };
        let inicio = Local::now().date_naive().checked_add_days(chrono::Days::new(10)).unwrap();
        let em = |dias: u64| inicio.checked_add_days(chrono::Days::new(dias)).unwrap().format("%Y-%m-%d").to_string();
        let escolhida = venda::previa(&banco, &Alcada::default(), &venda_de(vec![parcelado(&em(0), "P15D")], None)).unwrap();
        assert_eq!(escolhida.pagamentos[0].parcelas_detalhe.iter().map(|p| p.vencimento.clone()).collect::<Vec<_>>(), [em(0), em(15), em(30)]);
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(vec![parcelado("2020-01-01", "P1M")], None))), "vencimento_invalido");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(vec![parcelado(&em(0), "P9D")], None))), "intervalo_invalido");
        let avista = PagamentoDeEntrada { primeiro_vencimento: Some("2020-01-01".into()), periodicidade: Some("P9D".into()), ..pagamento(4, 11, "91,80") };
        assert!(venda::previa(&banco, &Alcada::default(), &venda_de(vec![avista], None)).is_ok());
        // Boleto em 1x fica a receber, com vencimento no mês seguinte; nunca entra como já pago.
        let boleto = venda::previa(&banco, &Alcada::default(), &venda_de(vec![pagamento(6, 14, "91,80")], None)).unwrap();
        assert_eq!((boleto.a_prazo.as_str(), boleto.pagamentos[0].a_prazo), ("91.80", true));
        let daqui_a_um_mes = Local::now().date_naive().checked_add_months(Months::new(1)).unwrap().format("%Y-%m-%d").to_string();
        assert_eq!(boleto.pagamentos[0].parcelas_detalhe[0].vencimento, daqui_a_um_mes);
        // Faltando cobrir 40,00 a prévia mostra o que resta; nada é gravado.
        let faltando = venda::previa(&banco, &Alcada::default(), &venda_de(vec![pagamento(3, 8, "51,80")], None)).unwrap();
        assert_eq!(faltando.restante, "40.00");
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 1);

        let recibo = venda::registrar(&banco, &operador, &Alcada::default(), &combinada).unwrap();
        assert_eq!((recibo.total.as_str(), recibo.entregue.as_deref(), recibo.troco.as_deref()), ("95.80", Some("50.00"), Some("18.20")));
        let situacao = recibo.pagamentos.iter().map(|p| (p.forma.as_str(), p.valor.as_str(), p.parcelas, p.a_prazo)).collect::<Vec<_>>();
        assert_eq!(
            situacao,
            [("Dinheiro", "31.80", 1, false), ("Cartão de crédito", "20.00", 1, false), ("Cartão de crédito", "44.00", 3, true)]
        );

        let operacao: Value = {
            let texto: String = banco
                .com(|c| c.query_row("SELECT operacao FROM fila WHERE id = ?1", [&recibo.operacao_id], |l| l.get(0)))
                .unwrap();
            serde_json::from_str(&texto).unwrap()
        };
        let dados = &operacao["dados"];
        assert_eq!((dados["valor"].as_str(), dados["valor_bruto"].as_str(), dados["valor_entregue"].as_str()), (Some("95.80"), Some("91.80"), Some("50.00")));
        let pagamentos = dados["pagamentos"].as_array().unwrap();
        assert_eq!(pagamentos.len(), 3);

        // O detalhe da venda é remontado da fila e bate com o recibo, com a bandeira junto da forma.
        let detalhes = crate::vendas::detalhes(&banco, &recibo.operacao_id).unwrap().venda;
        assert_eq!(
            (detalhes.total.as_str(), detalhes.acrescimos.as_str(), detalhes.entregue.as_deref(), detalhes.troco.as_deref()),
            ("95.80", "4.00", Some("50.00"), Some("18.20"))
        );
        assert_eq!(detalhes.itens.len(), 1);
        assert_eq!(detalhes.itens[0].subtotal, "91.80");
        assert!(detalhes.pagamentos[2].forma.starts_with("Cartão de crédito · "), "{}", detalhes.pagamentos[2].forma);
        assert_eq!(detalhes.pagamentos[2].parcelas_detalhe.len(), 3);
        assert!(detalhes.pagamentos[2].a_prazo && !detalhes.pagamentos[1].a_prazo);

        let hoje = Local::now().date_naive();
        let avista = &pagamentos[1];
        assert_eq!((avista["valor_base"].as_str(), avista["valor_total"].as_str(), avista["modalidade"].as_str()), (Some("20.00"), Some("20.00"), Some("avista")));
        assert_eq!(avista["parcelas"][0]["valor_receber"], "19.60");
        assert_eq!((avista["parcelas"][0]["status"].as_str(), avista["parcelas"][0]["data_pagamento"].as_str()), (Some("QUITADO"), Some(hoje.format("%Y-%m-%d").to_string().as_str())));

        // 3x com acréscimo: 44,00 em 14,66 + 14,66 + 14,68 (o centavo que sobra vai para a última), em aberto,
        // a primeira no mês seguinte e as outras de mês em mês; taxa de 3,5% em valor_receber.
        let prazo = &pagamentos[2];
        assert_eq!((prazo["valor_base"].as_str(), prazo["valor_total"].as_str(), prazo["modalidade"].as_str()), (Some("40.00"), Some("44.00"), Some("parcelado")));
        let parcelas = prazo["parcelas"].as_array().unwrap();
        let valores = parcelas.iter().map(|p| (p["numero_parcela"].as_str().unwrap(), p["valor"].as_str().unwrap(), p["valor_receber"].as_str().unwrap())).collect::<Vec<_>>();
        assert_eq!(valores, [("1/3", "14.66", "14.15"), ("2/3", "14.66", "14.15"), ("3/3", "14.68", "14.17")]);
        for (indice, parcela) in parcelas.iter().enumerate() {
            let esperado = hoje.checked_add_months(Months::new(1 + indice as u32)).unwrap().format("%Y-%m-%d").to_string();
            assert_eq!(parcela["data_vencimento"].as_str(), Some(esperado.as_str()));
            assert_eq!((parcela["status"].as_str(), parcela["valor_pago"].is_null(), parcela["data_pagamento"].is_null()), (Some("ABERTO"), true, true));
        }

        // Dinheiro na gaveta só conta o que foi pago em dinheiro; sem dinheiro, não há entregue nem troco.
        assert_eq!(caixa::resumo(&banco).unwrap().unwrap().valores.unwrap().saldo, "81.80");
        let pix = venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(vec![pagamento(5, 13, "91,80")], Some("200"))).unwrap();
        assert_eq!((pix.entregue, pix.troco), (None, None));
        let texto: String = banco.com(|c| c.query_row("SELECT operacao FROM fila WHERE id = ?1", [&pix.operacao_id], |l| l.get(0))).unwrap();
        assert!(serde_json::from_str::<Value>(&texto).unwrap()["dados"]["valor_entregue"].is_null());
        assert_eq!(caixa::resumo(&banco).unwrap().unwrap().valores.unwrap().saldo, "81.80");

        // O servidor aceita a venda combinada.
        fila::enviar(&banco, &mut dispositivo).await.unwrap();
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 0);
    });
}

#[test]
fn identifica_o_cliente_buscando_no_servidor_ou_cadastrando_na_fila() {
    use crate::{
        caixa, catalogo, cliente, configuracao, fila,
        sessao::entrar,
        venda::{self, Alcada, ClienteDeEntrada, EntradaDeVenda, ItemDeEntrada, PagamentoDeEntrada},
    };

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    let venda_de = |forma_id, condicao_id, cliente| EntradaDeVenda {
        itens: vec![ItemDeEntrada { id: 12, quantidade: "2".into(), valor_unitario: None, desconto: None }], // 91,80
        pagamentos: vec![PagamentoDeEntrada { forma_id, condicao_id, valor: "91,80".into(), primeiro_vencimento: None, periodicidade: None }],
        valor_entregue: None,
        desconto: None,
        vendedor_id: None,
        observacao: None,
        cliente,
    };
    let erro = |resultado: Resultado<venda::VendaRegistrada>| resultado.err().unwrap().codigo;

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let sessao = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap();
        let operador = sessao.operador.operador.clone();
        catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        caixa::abrir(&banco, &operador, "50", None).unwrap();

        // Busca no servidor: exige 3 caracteres.
        let codigo = cliente::buscar(&banco, &mut dispositivo, &sessao, "zu").await.err().unwrap().codigo;
        assert_eq!(codigo, "busca_curta");
        let achados = cliente::buscar(&banco, &mut dispositivo, &sessao, " zul ").await.unwrap();
        assert_eq!((achados[0].id, achados[0].nome.as_str()), (5, "Zuleide"));
        assert!(cliente::buscar(&banco, &mut dispositivo, &sessao, "xyz").await.unwrap().is_empty());

        // Cadastro: nome obrigatório, documento CPF ou CNPJ (guardado com pontuação).
        let invalido = |nome: &str, doc: &str| cliente::cadastrar(&banco, &operador, nome, doc).err().unwrap().codigo;
        assert_eq!(invalido("  ", ""), "nome_invalido");
        assert_eq!(invalido("Ana", "123"), "documento_invalido");
        // Dígitos verificadores errados e sequências repetidas não passam, nem de CPF nem de CNPJ.
        for falso in ["123.456.789-00", "111.111.111-11", "12.345.678/0001-96", "00000000000000"] {
            assert_eq!(invalido("Ana", falso), "documento_invalido", "{falso}");
        }
        let ana = cliente::cadastrar(&banco, &operador, " Ana Lima ", "12345678909").unwrap();
        assert_eq!((ana.nome.as_str(), ana.documento.as_deref()), ("Ana Lima", Some("123.456.789-09")));
        let sem_documento = cliente::cadastrar(&banco, &operador, "Bruno", "").unwrap();
        assert_eq!(sem_documento.documento, None);
        let cnpj = cliente::cadastrar(&banco, &operador, "Loja X", "12.345.678/0001-95").unwrap();
        assert_eq!(cnpj.documento.as_deref(), Some("12.345.678/0001-95"));

        // Cliente já conhecido do servidor: a venda cita o `cliente_id`.
        let dados_da = |id: &str| -> Value {
            let texto: String = banco.com(|c| c.query_row("SELECT operacao FROM fila WHERE id = ?1", [id], |l| l.get(0))).unwrap();
            serde_json::from_str(&texto).unwrap()
        };
        let conhecido = venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(3, 8, Some(ClienteDeEntrada::Existente { id: 5 }))).unwrap();
        let operacao = dados_da(&conhecido.operacao_id);
        assert_eq!((operacao["dados"]["cliente_id"].as_i64(), operacao["dados"]["cliente_operacao"].is_null()), (Some(5), true));

        // Cliente cadastrado aqui: a venda cita a operação e passa a depender dela, depois da abertura do caixa.
        let nova = venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(3, 8, Some(ClienteDeEntrada::Novo { operacao_id: ana.operacao_id.clone() }))).unwrap();
        let operacao = dados_da(&nova.operacao_id);
        assert!(operacao["dados"]["cliente_id"].is_null());
        assert_eq!(operacao["dados"]["cliente_operacao"], ana.operacao_id.as_str());
        let caixa_id = caixa::atual(&banco).unwrap().unwrap().operacao_id;
        assert_eq!(operacao["depende_de"], json!([caixa_id, ana.operacao_id]));
        let cadastro = dados_da(&ana.operacao_id);
        assert_eq!(cadastro["tipo"], "cliente.registrar");
        assert!(cadastro.get("caixa").is_none());
        assert_eq!(cadastro["dados"]["documento"], "123.456.789-09");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(3, 8, Some(ClienteDeEntrada::Novo { operacao_id: "x".into() })))), "cliente_inexistente");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(3, 8, Some(ClienteDeEntrada::Novo { operacao_id: conhecido.operacao_id.clone() })))), "cliente_inexistente");

        // As regras da configuração: cliente em toda venda, ou só quando fica saldo em aberto.
        let mut config = configuracao::ler(&banco).unwrap();
        config.operacao.exigir_cliente = true;
        banco.gravar(configuracao::CHAVE, &config).unwrap();
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(3, 8, None))), "cliente_obrigatorio");
        assert!(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(3, 8, Some(ClienteDeEntrada::Existente { id: 5 }))).is_ok());
        config.operacao.exigir_cliente = false;
        config.operacao.exigir_cliente_saldo_aberto = true;
        banco.gravar(configuracao::CHAVE, &config).unwrap();
        assert!(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(3, 8, None)).is_ok()); // à vista não exige
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(4, 12, None))), "cliente_obrigatorio");
        let a_prazo = venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(4, 12, Some(ClienteDeEntrada::Novo { operacao_id: ana.operacao_id.clone() }))).unwrap();
        assert!(a_prazo.pagamentos[0].a_prazo);
        // A nota promissória precisa de cada parcela com o vencimento: somam o valor do pagamento.
        let detalhe = &a_prazo.pagamentos[0].parcelas_detalhe;
        assert_eq!(detalhe.len() as i64, a_prazo.pagamentos[0].parcelas);
        assert_eq!(detalhe.iter().map(|p| p.numero).collect::<Vec<_>>(), (1..=detalhe.len() as i64).collect::<Vec<_>>());
        let soma: f64 = detalhe.iter().map(|p| p.valor.parse::<f64>().unwrap()).sum();
        assert!((soma - a_prazo.pagamentos[0].valor.parse::<f64>().unwrap()).abs() < 0.005);
        assert!(detalhe.windows(2).all(|par| par[0].vencimento < par[1].vencimento));

        // O servidor recebe o cadastro antes da venda que depende dele.
        fila::enviar(&banco, &mut dispositivo).await.unwrap();
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 0);
    });
}

#[test]
fn lista_os_cadastros_de_cliente_com_a_situacao_de_cada_envio() {
    use crate::{cliente, fila};

    let banco = Banco::em_memoria().unwrap();
    let operador = crate::api::Pessoa { id: 7, nome: "Maria".into() };
    assert!(cliente::cadastros(&banco).unwrap().is_empty());

    let ana = cliente::cadastrar(&banco, &operador, "Ana Lima", "123.456.789-09").unwrap();
    let bruno = cliente::cadastrar(&banco, &operador, "Bruno", "").unwrap();
    let carla = cliente::cadastrar(&banco, &operador, "Carla", "").unwrap();
    // Uma operação de outro tipo não aparece na lista.
    fila::enfileirar(&banco, "caixa.sangria", 7, json!({"valor": "1"})).unwrap();

    let nomes = |lista: &[cliente::CadastroDeCliente]| lista.iter().map(|c| c.nome.clone()).collect::<Vec<_>>();
    let lista = cliente::cadastros(&banco).unwrap();
    assert_eq!(nomes(&lista), ["Carla", "Bruno", "Ana Lima"]);
    assert!(lista.iter().all(|c| c.situacao == "pendente" && c.cliente_id.is_none() && c.mensagem.is_none()));
    assert_eq!(lista[2].documento.as_deref(), Some("123.456.789-09"));
    assert!(!lista[2].ocorrido_em.is_empty());

    let marcar = |id: &str, situacao: &str, resposta: Value| {
        banco
            .com(|c| c.execute("UPDATE fila SET situacao = ?2, resposta = ?3 WHERE id = ?1", (id, situacao, resposta.to_string())))
            .unwrap();
    };
    marcar(&ana.operacao_id, "confirmada", json!({"situacao": "confirmada", "servidor": {"cliente_id": 1381}, "erro": null}));
    marcar(&bruno.operacao_id, "recusada", json!({"situacao": "rejeitada", "erro": {"mensagem": "O documento do cliente precisa ser um CPF ou CNPJ."}}));
    // Conflito ou erro do servidor: continua na fila, mas já tem o motivo para mostrar.
    marcar(&carla.operacao_id, "pendente", json!({"situacao": "conflito", "erro": {"mensagem": "Tente de novo mais tarde."}}));

    let lista = cliente::cadastros(&banco).unwrap();
    let situacoes = lista.iter().map(|c| (c.situacao, c.cliente_id, c.mensagem.as_deref())).collect::<Vec<_>>();
    assert_eq!(
        situacoes,
        [
            ("pendente", None, Some("Tente de novo mais tarde.")),
            ("recusado", None, Some("O documento do cliente precisa ser um CPF ou CNPJ.")),
            ("enviado", Some(1381), None),
        ]
    );
}

#[test]
fn cancela_venda_do_caixa_tirando_o_dinheiro_dela_da_gaveta_e_respeitando_quem_pode() {
    use crate::{
        api::Pessoa,
        caixa, cancelamento, catalogo, fila,
        sessao::entrar,
        venda::{self, Alcada, EntradaDeVenda, ItemDeEntrada, PagamentoDeEntrada},
    };

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    let venda_de = |forma_id, condicao_id| EntradaDeVenda {
        itens: vec![ItemDeEntrada { id: 12, quantidade: "2".into(), valor_unitario: None, desconto: None }], // 91,80
        pagamentos: vec![PagamentoDeEntrada { forma_id, condicao_id, valor: "91,80".into(), primeiro_vencimento: None, periodicidade: None }],
        valor_entregue: None,
        desconto: None,
        vendedor_id: None,
        observacao: None,
        cliente: None,
    };
    let codigo = |resultado: Resultado<()>| resultado.err().unwrap().codigo;

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap().operador.operador.clone();
        let outro = Pessoa { id: 8, nome: "João".into() };
        catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();

        assert_eq!(codigo(cancelamento::cancelar(&banco, &operador, true, true, "x", "erro")), "caixa_fechado");
        caixa::abrir(&banco, &operador, "50", None).unwrap();

        let em_dinheiro = venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(3, 8)).unwrap();
        let no_pix = venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(5, 13)).unwrap();
        let saldo = |banco: &Banco| caixa::resumo(banco).unwrap().unwrap().valores.unwrap();
        assert_eq!((saldo(&banco).saldo.as_str(), saldo(&banco).quantidade_vendas), ("141.80", 2));

        // Mais nova primeiro, com o que cada um pode cancelar: sem a permissão, nada; com ela, só as próprias vendas.
        let listar = |pessoa: &Pessoa, admin, permissao| cancelamento::listar(&banco, pessoa, admin, permissao).unwrap();
        let lista = listar(&operador, false, false);
        assert_eq!(lista.iter().map(|v| v.numero_local).collect::<Vec<_>>(), [3, 2]);
        assert_eq!((lista[0].total.as_str(), lista[0].formas.clone(), lista[1].formas.clone()), ("91.80", vec!["Pix".to_string()], vec!["Dinheiro".to_string()]));
        assert!(lista.iter().all(|v| !v.pode_cancelar && !v.cancelada && !v.enviada));
        assert!(listar(&operador, false, true).iter().all(|v| v.pode_cancelar));
        assert!(listar(&outro, false, true).iter().all(|v| !v.pode_cancelar));
        assert!(listar(&outro, true, false).iter().all(|v| v.pode_cancelar));

        let cancelar = |pessoa: &Pessoa, admin, permissao, venda: &str, motivo: &str| cancelamento::cancelar(&banco, pessoa, admin, permissao, venda, motivo);
        assert_eq!(codigo(cancelar(&operador, false, false, &em_dinheiro.operacao_id, "troca")), "sem_permissao_cancelar");
        assert_eq!(codigo(cancelar(&outro, false, true, &em_dinheiro.operacao_id, "troca")), "sem_permissao_cancelar");
        assert_eq!(codigo(cancelar(&operador, false, true, &em_dinheiro.operacao_id, "  ")), "motivo_obrigatorio");
        assert_eq!(codigo(cancelar(&operador, false, true, &em_dinheiro.operacao_id, &"x".repeat(501))), "motivo_longo");
        assert_eq!(codigo(cancelar(&operador, false, true, "inexistente", "troca")), "venda_inexistente");

        // O operador cancela a própria venda; o dinheiro dela sai da gaveta e ela deixa de contar.
        cancelar(&operador, false, true, &em_dinheiro.operacao_id, " cliente desistiu ").unwrap();
        assert_eq!((saldo(&banco).saldo.as_str(), saldo(&banco).quantidade_vendas, saldo(&banco).vendas_em_dinheiro.as_str()), ("50.00", 1, "0.00"));
        assert_eq!(codigo(cancelar(&outro, true, true, &em_dinheiro.operacao_id, "de novo")), "venda_ja_cancelada");
        let lista = listar(&operador, false, true);
        assert_eq!(lista.iter().map(|v| (v.numero_local, v.cancelada, v.pode_cancelar)).collect::<Vec<_>>(), [(3, false, true), (2, true, false)]);

        // O cancelamento da venda no Pix não mexe na gaveta; quem administra cancela venda de outro.
        cancelar(&outro, true, false, &no_pix.operacao_id, "erro de digitação").unwrap();
        assert_eq!((saldo(&banco).saldo.as_str(), saldo(&banco).quantidade_vendas), ("50.00", 0));

        // Na fila: preso ao caixa e à venda, com o motivo sem espaços sobrando.
        let texto: String = banco
            .com(|c| c.query_row("SELECT operacao FROM fila WHERE json_extract(operacao, '$.tipo') = 'venda.cancelar' ORDER BY sequencia LIMIT 1", [], |l| l.get(0)))
            .unwrap();
        let operacao: Value = serde_json::from_str(&texto).unwrap();
        let caixa_id = caixa::atual(&banco).unwrap().unwrap().operacao_id;
        assert_eq!(operacao["dados"], json!({"venda": em_dinheiro.operacao_id, "motivo": "cliente desistiu"}));
        assert_eq!(operacao["depende_de"], json!([caixa_id, em_dinheiro.operacao_id]));
        assert_eq!(operacao["caixa"], caixa_id.as_str());

        // Tudo sai em ordem; depois do fechamento do caixa, nada mais se cancela aqui.
        fila::enviar(&banco, &mut dispositivo).await.unwrap();
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 0);
        caixa::fechar(&banco, &operador, false, "50", None).unwrap();
        assert_eq!(codigo(cancelar(&operador, true, true, &no_pix.operacao_id, "tarde")), "caixa_fechado");
    });
}

#[test]
fn aplica_desconto_no_item_e_no_total_respeitando_os_limites_do_pdv_e_do_operador() {
    use crate::{
        caixa, catalogo, configuracao,
        sessao::entrar,
        venda::{self, Alcada, EntradaDeVenda, ItemDeEntrada, PagamentoDeEntrada},
    };

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    // 2 × 45,90 = 91,80, com `item` de desconto na linha e `total` no total, pagos em dinheiro por `valor`.
    let venda_de = |item: Option<&str>, total: Option<&str>, valor: &str| EntradaDeVenda {
        itens: vec![ItemDeEntrada { id: 12, quantidade: "2".into(), valor_unitario: None, desconto: item.map(str::to_string) }],
        pagamentos: vec![PagamentoDeEntrada { forma_id: 3, condicao_id: 8, valor: valor.into(), primeiro_vencimento: None, periodicidade: None }],
        valor_entregue: None,
        desconto: total.map(str::to_string),
        vendedor_id: None,
        observacao: None,
        cliente: None,
    };
    let alcada = |maximo: &str| Alcada { aplicar_desconto: true, desconto_maximo: maximo.into() };
    let erro = |resultado: Resultado<venda::VendaRegistrada>| resultado.err().unwrap().codigo;

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap().operador.operador.clone();
        catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        caixa::abrir(&banco, &operador, "50", None).unwrap();

        // 10% no item (9,18) e 2,62 no total: 11,80 de desconto, 12,86% do bruto, e sobram 80,00.
        let completa = venda_de(Some("10%"), Some("2,62"), "80");
        assert_eq!(erro(venda::registrar(&banco, &operador, &Alcada::default(), &completa)), "desconto_proibido");
        assert_eq!(erro(venda::registrar(&banco, &operador, &alcada("12"), &completa)), "desconto_acima_do_limite");

        let totais = venda::totais_dos_itens(&banco, &alcada("15"), &completa.itens, completa.desconto.as_deref()).unwrap();
        assert_eq!((totais.bruto.as_str(), totais.descontos.as_str(), totais.liquido.as_str()), ("91.80", "11.80", "80.00"));
        let previa = venda::previa(&banco, &alcada("15"), &completa).unwrap();
        assert_eq!((previa.bruto.as_str(), previa.descontos.as_str(), previa.total_itens.as_str(), previa.restante.as_str()), ("91.80", "11.80", "80.00", "0.00"));

        // Os valores das formas precisam cobrir o que sobrou, não o bruto.
        assert_eq!(erro(venda::registrar(&banco, &operador, &alcada("15"), &venda_de(Some("10%"), Some("2,62"), "91,80"))), "pagamento_nao_fecha");
        // O limite do PDV também vale, e desligar o desconto no PDV vale mais que a alçada do operador.
        let mut config = configuracao::ler(&banco).unwrap();
        config.operacao.desconto_maximo_percentual = "10".into();
        banco.gravar(configuracao::CHAVE, &config).unwrap();
        assert_eq!(erro(venda::registrar(&banco, &operador, &alcada("15"), &completa)), "desconto_acima_do_limite");
        config.operacao.desconto_maximo_percentual = "100".into();
        config.operacao.permitir_desconto = false;
        banco.gravar(configuracao::CHAVE, &config).unwrap();
        assert_eq!(erro(venda::registrar(&banco, &operador, &alcada("15"), &completa)), "desconto_proibido");
        config.operacao.permitir_desconto = true;
        banco.gravar(configuracao::CHAVE, &config).unwrap();

        // Descontos que não se entendem ou que zeram o valor.
        for (item, total) in [(Some("abc"), None), (Some("100%"), None), (Some("91,80"), None), (None, Some("-1")), (Some("5%"), Some("200%"))] {
            assert_eq!(erro(venda::registrar(&banco, &operador, &alcada("100"), &venda_de(item, total, "80"))), "desconto_invalido", "{item:?} {total:?}");
        }

        // Percentual no total incide sobre o que sobrou dos itens: 10% de 91,80 = 9,18.
        let so_total = venda::previa(&banco, &alcada("15"), &venda_de(None, Some("10%"), "82,62")).unwrap();
        assert_eq!((so_total.descontos.as_str(), so_total.total_itens.as_str()), ("9.18", "82.62"));

        // A venda sai no formato que o servidor confere: subtotal do item com desconto, desconto_adicional à parte,
        // valor bruto intacto, e a gaveta recebe só o que foi pago.
        let recibo = venda::registrar(&banco, &operador, &alcada("15"), &completa).unwrap();
        assert_eq!(recibo.total, "80.00");
        // O comprovante sai com os valores já refeitos pelo núcleo.
        let linha = &recibo.itens[0];
        assert_eq!((linha.nome.as_str(), linha.quantidade.as_str(), linha.valor_unitario.as_str(), linha.desconto.as_str(), linha.subtotal.as_str()), ("Jogo de copos", "2.000", "45.90000", "9.18", "82.62"));
        assert_eq!((recibo.bruto.as_str(), recibo.descontos.as_str(), recibo.acrescimos.as_str()), ("91.80", "11.80", "0.00"));
        let texto: String = banco.com(|c| c.query_row("SELECT operacao FROM fila WHERE id = ?1", [&recibo.operacao_id], |l| l.get(0))).unwrap();
        let dados = &serde_json::from_str::<Value>(&texto).unwrap()["dados"];
        assert_eq!((dados["itens"][0]["desconto"].as_str(), dados["itens"][0]["subtotal"].as_str(), dados["itens"][0]["acrescimo"].as_bool()), (Some("9.18"), Some("82.62"), Some(false)));
        assert_eq!((dados["desconto_adicional"].as_str(), dados["valor_bruto"].as_str(), dados["valor"].as_str()), (Some("2.62"), Some("91.80"), Some("80.00")));
        assert_eq!(dados["pagamentos"][0]["valor_total"], "80.00");
        assert_eq!(caixa::resumo(&banco).unwrap().unwrap().valores.unwrap().saldo, "130.00");
    });
}

#[test]
fn grava_o_vendedor_do_catalogo_e_a_observacao_da_venda() {
    use crate::{
        caixa, catalogo,
        sessao::entrar,
        venda::{self, Alcada, EntradaDeVenda, ItemDeEntrada, PagamentoDeEntrada},
    };

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    let venda_de = |vendedor_id, observacao: Option<&str>| EntradaDeVenda {
        itens: vec![ItemDeEntrada { id: 12, quantidade: "1".into(), valor_unitario: None, desconto: None }],
        pagamentos: vec![PagamentoDeEntrada { forma_id: 3, condicao_id: 8, valor: "45,90".into(), primeiro_vencimento: None, periodicidade: None }],
        valor_entregue: None,
        desconto: None,
        vendedor_id,
        observacao: observacao.map(str::to_string),
        cliente: None,
    };

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap().operador.operador.clone();
        catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        caixa::abrir(&banco, &operador, "50", None).unwrap();

        let vendedores = venda::vendedores(&banco).unwrap();
        assert_eq!(vendedores.iter().map(|v| (v.id, v.nome.as_str())).collect::<Vec<_>>(), [(5, "Maria")]);

        let codigo = |entrada| venda::registrar(&banco, &operador, &Alcada::default(), &entrada).err().unwrap().codigo;
        assert_eq!(codigo(venda_de(Some(99), None)), "vendedor_inexistente");
        assert_eq!(codigo(venda_de(None, Some(&"x".repeat(256)))), "observacao_longa");

        let recibo = venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(Some(5), Some("  entregar à tarde "))).unwrap();
        let texto: String = banco.com(|c| c.query_row("SELECT operacao FROM fila WHERE id = ?1", [&recibo.operacao_id], |l| l.get(0))).unwrap();
        let dados = &serde_json::from_str::<Value>(&texto).unwrap()["dados"];
        assert_eq!((dados["vendedor_id"].as_i64(), dados["observacao"].as_str()), (Some(5), Some("entregar à tarde")));
        assert_eq!((recibo.vendedor.as_deref(), recibo.observacao.as_deref()), (Some("Maria"), Some("entregar à tarde")));

        // Em branco vira nulo, não texto vazio.
        let sem = venda::registrar(&banco, &operador, &Alcada::default(), &venda_de(None, Some("   "))).unwrap();
        let texto: String = banco.com(|c| c.query_row("SELECT operacao FROM fila WHERE id = ?1", [&sem.operacao_id], |l| l.get(0))).unwrap();
        let dados = &serde_json::from_str::<Value>(&texto).unwrap()["dados"];
        assert!(dados["vendedor_id"].is_null() && dados["observacao"].is_null());
    });
}

#[test]
fn sangria_suprimento_e_fechamento_fecham_o_saldo_da_gaveta() {
    use crate::{
        api::Pessoa,
        caixa::{self, Movimento},
        catalogo, fila,
        sessao::entrar,
        venda::{self, Alcada, EntradaDeVenda, ItemDeEntrada, PagamentoDeEntrada},
    };

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap().operador.operador.clone();
        catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();

        let codigo = |resultado: Resultado<()>| resultado.err().unwrap().codigo;
        assert_eq!(codigo(caixa::movimentar(&banco, &operador, false, Movimento::Suprimento, "10", Some("troco"))), "caixa_fechado");

        caixa::abrir(&banco, &operador, "50", None).unwrap();
        let venda = EntradaDeVenda {
            itens: vec![ItemDeEntrada { id: 12, quantidade: "2".into(), valor_unitario: None, desconto: None }],
            pagamentos: vec![PagamentoDeEntrada { forma_id: 3, condicao_id: 8, valor: "91,80".into(), primeiro_vencimento: None, periodicidade: None }],
            valor_entregue: Some("100".into()),
            desconto: None,
        vendedor_id: None,
        observacao: None,
            cliente: None,
        };
        venda::registrar(&banco, &operador, &Alcada::default(), &venda).unwrap(); // 91,80 em dinheiro (o troco não fica na gaveta)

        let saldo = |banco: &Banco| caixa::resumo(banco).unwrap().unwrap().valores.unwrap().saldo;
        assert_eq!(saldo(&banco), "141.80");

        // Regras de quem pode e do que é exigido.
        let outra = Pessoa { id: 8, nome: "João".into() };
        assert_eq!(codigo(caixa::movimentar(&banco, &outra, false, Movimento::Suprimento, "10", Some("x"))), "caixa_de_outro_operador");
        assert_eq!(codigo(caixa::movimentar(&banco, &operador, false, Movimento::Suprimento, "10", Some("  "))), "motivo_obrigatorio");
        assert_eq!(codigo(caixa::movimentar(&banco, &operador, false, Movimento::Suprimento, "0", Some("x"))), "valor_invalido");
        assert_eq!(codigo(caixa::movimentar(&banco, &operador, false, Movimento::Sangria, "141,81", Some("cofre"))), "sangria_maior_que_saldo");
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 2); // só a abertura e a venda

        caixa::movimentar(&banco, &operador, false, Movimento::Suprimento, "20", Some("troco")).unwrap();
        caixa::movimentar(&banco, &outra, true, Movimento::Sangria, "30,50", Some("cofre")).unwrap(); // administrador pode
        assert_eq!(saldo(&banco), "131.30");

        // Contou 130: falta de 1,30, que exige justificativa.
        let erro = caixa::fechar(&banco, &operador, false, "130", None).err().unwrap();
        assert_eq!(erro.codigo, "justificativa_obrigatoria");
        assert!(caixa::atual(&banco).unwrap().is_some());
        assert_eq!(codigo(caixa::fechar(&banco, &outra, false, "130", Some("x")).map(|_| ())), "caixa_de_outro_operador");

        let fechamento = caixa::fechar(&banco, &operador, false, "130", Some("troco errado")).unwrap();
        assert_eq!((fechamento.esperado.as_deref(), fechamento.contado.as_str(), fechamento.diferenca.as_deref()), (Some("131.30"), "130.00", Some("-1.30")));
        assert!(caixa::atual(&banco).unwrap().is_none());
        assert!(caixa::resumo(&banco).unwrap().is_none());

        // Tudo sai na ordem, preso ao caixa que foi aberto.
        let tipos: Vec<(String, Value)> = banco
            .com(|c| {
                let mut q = c.prepare("SELECT operacao FROM fila ORDER BY sequencia")?;
                q.query_map([], |l| l.get::<_, String>(0))?
                    .map(|t| Ok::<_, rusqlite::Error>((String::new(), serde_json::from_str::<Value>(&t?).unwrap())))
                    .collect()
            })
            .unwrap();
        let nomes: Vec<&str> = tipos.iter().map(|(_, o)| o["tipo"].as_str().unwrap()).collect();
        assert_eq!(nomes, ["caixa.abrir", "venda.registrar", "caixa.suprimento", "caixa.sangria", "caixa.fechar"]);
        let abertura = tipos[0].1["id"].as_str().unwrap();
        assert_eq!(tipos[4].1["caixa"], abertura);
        assert_eq!(tipos[4].1["dados"], json!({"valor_contado": "130.00", "motivo": "troco errado"}));
        assert_eq!(tipos[3].1["operador_id"], 8); // quem fez a sangria (o administrador)
        assert_eq!(tipos[3].1["dados"], json!({"valor": "30.50", "motivo": "cofre"}));

        fila::enviar(&banco, &mut dispositivo).await.unwrap();
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 0);

        // Na conferência cega a diferença não exige observação.
        let mut cega = crate::configuracao::ler(&banco).unwrap();
        cega.operacao.conferencia_cega = true;
        cega.plano_contas_id = cega.plano_contas_id.or(Some(1));
        crate::configuracao::salvar(&banco, &cega).unwrap();
        caixa::abrir(&banco, &operador, "50", None).unwrap();
        let cego = caixa::fechar(&banco, &operador, false, "40", None).unwrap();
        assert_eq!((cego.contado.as_str(), cego.esperado, cego.diferenca), ("40.00", None, None));
    });
}

/// Roda o fluxo inteiro contra um ClickFinanças de verdade. Fora do `cargo test` comum: precisa de servidor e de
/// um código de ativação novo a cada execução.
///
/// `PDV_URL=http://dev.localhost:8000 PDV_CODIGO=XXXX-XXXX PDV_EMAIL=... PDV_SENHA=... \
///  cargo test --offline servidor_real -- --ignored --nocapture`
#[test]
#[ignore = "precisa de um servidor ClickFinanças e de um código de ativação"]
fn servidor_real_vende_cancela_e_fecha_o_caixa() {
    use crate::{
        api::Pessoa,
        caixa::{self, Movimento},
        cancelamento, catalogo, cliente, fila,
        sessao::entrar,
        venda::{self, Alcada, ClienteDeEntrada, EntradaDeVenda, ItemDeEntrada, PagamentoDeEntrada},
    };

    let variavel = |nome: &str| std::env::var(nome).unwrap_or_else(|_| panic!("defina {nome}"));
    let (url, codigo, email, senha) = (variavel("PDV_URL"), variavel("PDV_CODIGO"), variavel("PDV_EMAIL"), variavel("PDV_SENHA"));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    let despejar = |banco: &Banco, titulo: &str| {
        println!("--- fila: {titulo}");
        let linhas: Vec<(i64, String, String, Option<String>)> = banco
            .com(|c| {
                let mut q = c.prepare("SELECT sequencia, json_extract(operacao,'$.tipo'), situacao, resposta FROM fila ORDER BY sequencia")?;
                let l = q.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?;
                l.collect::<rusqlite::Result<Vec<_>>>()
            })
            .unwrap();
        for (sequencia, tipo, situacao, resposta) in linhas {
            let resposta: Value = resposta.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
            println!("#{sequencia} {tipo} [{situacao}] {}", resposta);
        }
    };

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, &codigo), "PC de teste (Claude)", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let sessao = entrar(&banco, &mut dispositivo, &email, &senha).await.unwrap();
        let operador: Pessoa = sessao.operador.operador.clone();
        let p = &sessao.operador.permissoes;
        println!("operador {} | admin={} desconto={} desconto_max={}%", operador.nome, p.administrador, p.aplicar_desconto, sessao.operador.desconto_maximo_percentual);
        let alcada = Alcada { aplicar_desconto: p.aplicar_desconto, desconto_maximo: sessao.operador.desconto_maximo_percentual.clone() };
        let administrador = p.administrador;
        let pode_cancelar = true;

        let situacao = catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        println!("catálogo: {situacao:?}");
        println!("saldos: {:?}", catalogo::sincronizar_saldos(&banco, &mut dispositivo).await);
        let formas = venda::formas(&banco).unwrap();
        for f in &formas {
            println!("forma {} {} [{}]: {}", f.id, f.nome, f.tipo, f.condicoes.iter().map(|c| format!("{}={}x ac{} tx{}", c.id, c.parcelas, c.acrescimo, c.taxa)).collect::<Vec<_>>().join(", "));
        }
        println!("vendedores: {:?}", venda::vendedores(&banco).unwrap().len());

        // Produtos com preço para vender.
        let dados: Vec<(i64, String)> = banco
            .com(|c| {
                let mut q = c.prepare("SELECT id, dados FROM catalogo WHERE tipo = 'produto' AND json_extract(dados,'$.preco') IS NOT NULL AND CAST(json_extract(dados,'$.preco') AS REAL) > 0 ORDER BY id LIMIT 4")?;
                let l = q.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?;
                l.collect::<rusqlite::Result<Vec<_>>>()
            })
            .unwrap();
        assert!(dados.len() >= 2, "o tenant precisa de ao menos 2 produtos com preço");
        for (id, d) in &dados { println!("produto {id}: {d}"); }
        let item = |id: i64| ItemDeEntrada { id, quantidade: "1".into(), valor_unitario: None, desconto: None };
        let (a, b) = (dados[0].0, dados[1].0);

        let dinheiro = formas.iter().find(|f| f.tipo.to_uppercase().contains("DINHEIRO")).expect("forma dinheiro");
        let cond_dinheiro = dinheiro.condicoes.iter().find(|c| c.parcelas == 1).expect("à vista").id;
        let cartao = formas.iter().find(|f| f.condicoes.iter().any(|c| c.parcelas > 1));
        let entrada = |itens: Vec<ItemDeEntrada>, forma: i64, cond: i64, valor: String, entregue: Option<&str>, desconto: Option<&str>, cliente: Option<ClienteDeEntrada>| EntradaDeVenda {
            itens, pagamentos: vec![PagamentoDeEntrada { forma_id: forma, condicao_id: cond, valor, primeiro_vencimento: None, periodicidade: None }],
            valor_entregue: entregue.map(Into::into), desconto: desconto.map(Into::into), vendedor_id: None, observacao: Some("teste do PDV desktop".into()), cliente,
        };

        let aberto = caixa::abrir(&banco, &operador, "100", None).unwrap();
        println!("caixa aberto localmente: {}", aberto.operacao_id);

        // 1) dinheiro com troco
        let t = venda::totais_dos_itens(&banco, &alcada, &[item(a)], None).unwrap();
        let v1 = venda::registrar(&banco, &operador, &alcada, &entrada(vec![item(a)], dinheiro.id, cond_dinheiro, t.liquido.clone(), Some("500"), None, None)).unwrap();
        println!("venda 1 total {} troco {:?}", v1.total, v1.troco);
        // 2) dois itens com desconto de 10% (se o operador pode)
        let desconto = if alcada.aplicar_desconto { Some("10%") } else { None };
        let t = venda::totais_dos_itens(&banco, &alcada, &[item(a), item(b)], desconto).unwrap();
        let v2 = venda::registrar(&banco, &operador, &alcada, &entrada(vec![item(a), item(b)], dinheiro.id, cond_dinheiro, t.liquido.clone(), Some("500"), desconto, None)).unwrap();
        println!("venda 2 bruto {} desc {} total {}", t.bruto, t.descontos, v2.total);
        // 3) parcelado com acréscimo/taxa
        if let Some(f) = cartao {
            let c = f.condicoes.iter().find(|c| c.parcelas > 1).unwrap();
            let t = venda::totais_dos_itens(&banco, &alcada, &[item(b)], None).unwrap();
            match venda::registrar(&banco, &operador, &alcada, &entrada(vec![item(b)], f.id, c.id, t.liquido.clone(), None, None, None)) {
                Ok(v) => println!("venda 3 ({} {}x) total {}", f.nome, c.parcelas, v.total),
                Err(e) => println!("venda 3 recusada localmente: {} {}", e.codigo, e.mensagem),
            }
        }
        // 4) cliente novo cadastrado na fila
        let novo = cliente::cadastrar(&banco, &operador, "Cliente Teste PDV Desktop", "529.982.247-25").unwrap();
        let t = venda::totais_dos_itens(&banco, &alcada, &[item(a)], None).unwrap();
        let v4 = venda::registrar(&banco, &operador, &alcada, &entrada(vec![item(a)], dinheiro.id, cond_dinheiro, t.liquido.clone(), Some("500"), None, Some(ClienteDeEntrada::Novo { operacao_id: novo.operacao_id.clone() }))).unwrap();
        println!("venda 4 (cliente novo) total {}", v4.total);
        // 5) cliente existente achado no servidor
        let mut existente = None;
        for termo in ["Ana", "Mar", "Joa", "Cli", "Con"] {
            if let Ok(lista) = cliente::buscar(&banco, &mut dispositivo, &sessao, termo).await {
                println!("busca '{termo}': {} cliente(s)", lista.len());
                if let Some(c) = lista.into_iter().next() { existente = Some(c); break; }
            }
        }
        if let Some(c) = existente {
            let t = venda::totais_dos_itens(&banco, &alcada, &[item(b)], None).unwrap();
            let v5 = venda::registrar(&banco, &operador, &alcada, &entrada(vec![item(b)], dinheiro.id, cond_dinheiro, t.liquido.clone(), Some("500"), None, Some(ClienteDeEntrada::Existente { id: c.id }))).unwrap();
            println!("venda 5 (cliente {} #{}) total {}", c.nome, c.id, v5.total);
        }
        // 6) cancela a venda 1, sangria
        cancelamento::cancelar(&banco, &operador, administrador, pode_cancelar, &v1.operacao_id, "Teste de cancelamento do PDV desktop").unwrap();
        caixa::movimentar(&banco, &operador, administrador, Movimento::Sangria, "10", Some("teste")).unwrap();

        despejar(&banco, "antes do envio");
        let resumo = fila::enviar(&banco, &mut dispositivo).await;
        println!("envio: {resumo:?}");
        despejar(&banco, "depois do envio");
        for _ in 0..2 {
            if fila::resumo(&banco).unwrap().pendentes == 0 { break; }
            let r = fila::enviar(&banco, &mut dispositivo).await;
            println!("reenvio: {r:?}");
        }
        despejar(&banco, "depois do reenvio");

        let resumo = caixa::resumo(&banco).unwrap().unwrap();
        println!("resumo do caixa: {resumo:?}");
        let fech = caixa::fechar(&banco, &operador, administrador, "100", Some("teste")).map(|f| (f.esperado, f.contado, f.diferenca));
        println!("fechamento (contando 100): {fech:?}");
        if fech.is_err() {
            return;
        }
        let r = fila::enviar(&banco, &mut dispositivo).await;
        println!("envio do fechamento: {r:?}");
        despejar(&banco, "final");
    });
}

/// Emite a NFC-e de uma venda contra um servidor de verdade (com o IntegraNotas simulado ou o de homologação).
/// Mesmas variáveis do teste acima; precisa de um código de ativação novo a cada execução.
/// `PDV_NFCE_CPF` (opcional) vai na nota. O cenário do simulador é escolhido no servidor
/// (`php artisan integranotas:simular <cenario> --tenant=dev`) antes de rodar.
#[test]
#[ignore = "precisa de um servidor ClickFinanças e de um código de ativação"]
fn servidor_real_emite_a_nfce_da_venda() {
    use crate::{
        api::Pessoa,
        caixa, catalogo, fila, nfce,
        sessao::entrar,
        venda::{self, Alcada, EntradaDeVenda, ItemDeEntrada, PagamentoDeEntrada},
    };

    let variavel = |nome: &str| std::env::var(nome).unwrap_or_else(|_| panic!("defina {nome}"));
    let (url, codigo, email, senha) = (variavel("PDV_URL"), variavel("PDV_CODIGO"), variavel("PDV_EMAIL"), variavel("PDV_SENHA"));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, &codigo), "PC de teste NFC-e (Claude)", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let sessao = entrar(&banco, &mut dispositivo, &email, &senha).await.unwrap();
        let operador: Pessoa = sessao.operador.operador.clone();
        let p = &sessao.operador.permissoes;
        let alcada = Alcada { aplicar_desconto: p.aplicar_desconto, desconto_maximo: sessao.operador.desconto_maximo_percentual.clone() };
        catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();

        let produto: i64 = std::env::var("PDV_PRODUTO").ok().and_then(|id| id.parse().ok()).unwrap_or_else(|| {
            banco
                .com(|c| c.query_row("SELECT id FROM catalogo WHERE tipo = 'produto' AND CAST(json_extract(dados,'$.preco') AS REAL) > 0 ORDER BY id LIMIT 1", [], |l| l.get(0)))
                .unwrap()
        });
        let formas = venda::formas(&banco).unwrap();
        let dinheiro = formas.iter().find(|f| f.tipo.to_uppercase().contains("DINHEIRO")).expect("forma dinheiro");
        let condicao = dinheiro.condicoes.iter().find(|c| c.parcelas == 1).expect("à vista").id;
        let itens = vec![ItemDeEntrada { id: produto, quantidade: "1".into(), valor_unitario: None, desconto: None }];

        caixa::abrir(&banco, &operador, "100", None).unwrap();
        let totais = venda::totais_dos_itens(&banco, &alcada, &itens, None).unwrap();
        let registrada = venda::registrar(&banco, &operador, &alcada, &EntradaDeVenda {
            itens,
            pagamentos: vec![PagamentoDeEntrada { forma_id: dinheiro.id, condicao_id: condicao, valor: totais.liquido.clone(), primeiro_vencimento: None, periodicidade: None }],
            valor_entregue: Some("500".into()),
            desconto: None,
            vendedor_id: None,
            observacao: Some("teste da NFC-e".into()),
            cliente: None,
        })
        .unwrap();
        println!("venda {} total {}", registrada.operacao_id, registrada.total);

        let cpf = std::env::var("PDV_NFCE_CPF").ok();
        // A emissão sobe a fila sozinha: a venda ainda está só no computador.
        let nota = nfce::emitir(&banco, &mut dispositivo, &sessao, &registrada.operacao_id, cpf.as_deref(), None, std::env::var("PDV_NFCE_MOTIVO").ok().as_deref()).await;
        println!("emitir: {nota:#?}");
        println!("fila pendente: {:?}", fila::resumo(&banco).unwrap());
        let linhas: Vec<(String, Option<String>)> = banco
            .com(|c| {
                let mut q = c.prepare("SELECT situacao, resposta FROM fila ORDER BY sequencia")?;
                let l = q.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?;
                l.collect::<rusqlite::Result<Vec<_>>>()
            })
            .unwrap();
        println!("fila: {linhas:#?}");

        if let Ok(nota) = nota.as_ref() {
            if nota.nfce_id.is_some() {
                println!("consultar: {:#?}", nfce::consultar(&banco, &mut dispositivo, &sessao, &registrada.operacao_id).await);
                let pasta = std::env::temp_dir().join("pdv-nfce-real");
                nfce::guardar_arquivos(&banco, &mut dispositivo, &sessao, &pasta, &registrada.operacao_id).await;
                println!("arquivos guardados em {}: {:?}", pasta.display(), std::fs::read_dir(pasta.join("nfce")).map(|d| d.map(|e| e.unwrap().file_name()).collect::<Vec<_>>()));
                for tipo in ["danfe", "xml"] {
                    match nfce::arquivo(&banco, &mut dispositivo, &sessao, &registrada.operacao_id, tipo).await {
                        Ok(bytes) => println!("{tipo}: {} bytes, começa com {:?}", bytes.len(), String::from_utf8_lossy(&bytes[..bytes.len().min(14)])),
                        Err(erro) => println!("{tipo}: {erro:?}"),
                    }
                }
                if std::env::var("PDV_NFCE_CANCELAR").is_ok() {
                    // Os dois passos: a nota na SEFAZ e depois a venda, que o servidor só aceita com a nota cancelada.
                    let pasta = std::env::temp_dir().join("pdv-real-cancelamento");
                    let feito = crate::cancelamento::cancelar_com_nota(
                        &banco, &mut dispositivo, &sessao, &pasta, &operador, p.administrador, true, &registrada.operacao_id,
                        "Teste de cancelamento da NFC-e no PDV desktop", true,
                    )
                    .await;
                    println!("cancelar nota e venda: {feito:?}");
                    println!("envio do cancelamento: {:?}", fila::enviar(&banco, &mut dispositivo).await);
                    println!("situação da nota: {:?}", nfce::da_venda(&banco, &registrada.operacao_id).map(|n| n.map(|n| n.situacao)));
                }
            }
        }

        println!("produtos incompletos: {:?}", nfce::produtos_incompletos(&banco, &mut dispositivo, &sessao).await.map(|l| l.len()));
        println!("pendências: {:?}", nfce::pendencias(&banco).map(|l| l.into_iter().map(|p| (p.motivo, p.mensagem)).collect::<Vec<_>>()));
        println!("contingência da empresa: {:?}", nfce::situacao_da_contingencia(&banco, &mut dispositivo, &sessao).await);
        if std::env::var("PDV_NFCE_TRANSMITIR").is_ok() {
            println!("transmitir: {:?}", nfce::transmitir_contingencia(&banco, &mut dispositivo, &sessao).await);
        }

        // Deixa o caixa fechado no servidor: o próximo teste abre o dele sem conflito.
        let saldo = caixa::resumo(&banco).unwrap().unwrap().valores.map(|v| v.saldo).unwrap_or_else(|| "100".into());
        println!("fechamento: {:?}", caixa::fechar(&banco, &operador, p.administrador, &saldo, None).map(|f| f.diferenca));
        println!("envio do fechamento: {:?}", fila::enviar(&banco, &mut dispositivo).await);
    });
}

#[test]
fn cliente_bloqueado_trava_guarda_o_bloqueio_e_libera_sozinho() {
    use crate::ativacao::{bloqueio, verificar_bloqueio};

    let servidor = Arc::new(Mutex::new(Servidor::default()));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        // Sem terminal ativado não há o que bloquear.
        assert_eq!(verificar_bloqueio(&banco, &mut Dispositivo { cofre: &cofre, token: &mut token }).await.unwrap(), None);
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC do balcão", true).await.unwrap();
        assert_eq!(verificar_bloqueio(&banco, &mut Dispositivo { cofre: &cofre, token: &mut token }).await.unwrap(), None);

        // O suporte bloqueia: a próxima conferência trava e guarda a mensagem.
        servidor.lock().unwrap().bloqueado = true;
        let travado = verificar_bloqueio(&banco, &mut Dispositivo { cofre: &cofre, token: &mut token }).await.unwrap().expect("bloqueado");
        assert!(travado.mensagem.contains("suporte"));
        // Bloquear não revoga o dispositivo nem apaga o vínculo.
        assert!(!estado(&banco).unwrap().unwrap().revogado);

        // Com o token vencido o 423 também vem do pedido de token (bloqueio vem antes da autenticação) e não vira laço.
        token = TokenGuardado::default();
        let ainda = verificar_bloqueio(&banco, &mut Dispositivo { cofre: &cofre, token: &mut token }).await.unwrap().unwrap();
        assert_eq!(ainda.desde_ms, travado.desde_ms, "o horário do primeiro bloqueio é mantido");

        // Erro que não é 423 (servidor fora, 500) não destrava: só uma resposta boa do servidor libera.
        assert!(bloqueio(&banco).unwrap().is_some());

        // O suporte desbloqueia: a conferência seguinte libera sozinha.
        servidor.lock().unwrap().bloqueado = false;
        assert_eq!(verificar_bloqueio(&banco, &mut Dispositivo { cofre: &cofre, token: &mut token }).await.unwrap(), None);
        assert!(bloqueio(&banco).unwrap().is_none());
    });
}
