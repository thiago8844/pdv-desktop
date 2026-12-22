use std::{path::Path, sync::Mutex};

use rusqlite::{Connection, OptionalExtension};
use serde::{Serialize, de::DeserializeOwned};

use crate::erro::Resultado;

/// Uma entrada por versão do esquema. Nunca altere uma já publicada: acrescente outra.
const MIGRACOES: &[&str] = &[
    "CREATE TABLE configuracao (chave TEXT PRIMARY KEY, valor TEXT NOT NULL) STRICT;",
    "CREATE TABLE fila (
        sequencia INTEGER PRIMARY KEY,
        id TEXT NOT NULL UNIQUE,
        operacao TEXT NOT NULL,
        situacao TEXT NOT NULL CHECK (situacao IN ('pendente', 'confirmada', 'recusada')),
        resposta TEXT
    ) STRICT;",
    // Catálogo baixado de GET /catalogo: um registro por tipo e id, com os dados como JSON.
    "CREATE TABLE catalogo (
        tipo TEXT NOT NULL,
        id INTEGER NOT NULL,
        dados TEXT NOT NULL,
        PRIMARY KEY (tipo, id)
    ) STRICT;",
    // Saldo de estoque informativo de GET /estoque/saldos: quem decide se a venda cabe é o servidor.
    "CREATE TABLE saldo (
        id INTEGER PRIMARY KEY,
        saldo TEXT NOT NULL
    ) STRICT;",
    // NFC-e de cada venda (chave = id da operação venda.registrar). O servidor emite; aqui fica o andamento.
    "CREATE TABLE nfce (
        venda TEXT PRIMARY KEY,
        situacao TEXT NOT NULL CHECK (situacao IN ('pendente', 'emitindo', 'autorizada', 'contingencia', 'rejeitada', 'incerta', 'cancelada')),
        nfce_id INTEGER,
        numero INTEGER,
        serie INTEGER,
        chave TEXT,
        imprimivel INTEGER NOT NULL DEFAULT 0,
        codigo TEXT,
        mensagem TEXT,
        erros TEXT NOT NULL DEFAULT '[]',
        cpf TEXT,
        email TEXT,
        tentativas INTEGER NOT NULL DEFAULT 0,
        atualizado_em TEXT NOT NULL
    ) STRICT;",
];

pub struct Banco(Mutex<Connection>);

impl Banco {
    pub fn abrir(caminho: &Path) -> Resultado<Self> {
        Self::preparar(Connection::open(caminho)?)
    }

    #[cfg(test)]
    pub fn em_memoria() -> Resultado<Self> {
        Self::preparar(Connection::open_in_memory()?)
    }

    fn preparar(mut conexao: Connection) -> Resultado<Self> {
        conexao.pragma_update(None, "journal_mode", "WAL")?;
        conexao.pragma_update(None, "synchronous", "FULL")?;

        let versao: u32 = conexao.query_row("PRAGMA user_version", [], |linha| linha.get(0))?;
        for (indice, sql) in MIGRACOES.iter().enumerate().skip(versao as usize) {
            let transacao = conexao.transaction()?;
            transacao.execute_batch(sql)?;
            transacao.pragma_update(None, "user_version", indice as u32 + 1)?;
            transacao.commit()?;
        }

        Ok(Self(Mutex::new(conexao)))
    }

    /// Acesso direto à conexão para consultas próprias de um módulo.
    pub fn com<T>(&self, uso: impl FnOnce(&mut Connection) -> rusqlite::Result<T>) -> Resultado<T> {
        let mut conexao = self.0.lock().expect("banco local");
        Ok(uso(&mut conexao)?)
    }

    pub fn ler<T: DeserializeOwned>(&self, chave: &str) -> Resultado<Option<T>> {
        let conexao = self.0.lock().expect("banco local");
        let valor: Option<String> = conexao
            .query_row(
                "SELECT valor FROM configuracao WHERE chave = ?1",
                [chave],
                |linha| linha.get(0),
            )
            .optional()?;

        Ok(valor
            .map(|texto| serde_json::from_str(&texto))
            .transpose()?)
    }

    pub fn gravar<T: Serialize>(&self, chave: &str, valor: &T) -> Resultado<()> {
        self.0.lock().expect("banco local").execute(
            "INSERT INTO configuracao (chave, valor) VALUES (?1, ?2) ON CONFLICT (chave) DO UPDATE SET valor = ?2",
            (chave, serde_json::to_string(valor)?),
        )?;
        Ok(())
    }

    pub fn apagar(&self, chave: &str) -> Resultado<()> {
        self.0
            .lock()
            .expect("banco local")
            .execute("DELETE FROM configuracao WHERE chave = ?1", [chave])?;
        Ok(())
    }
}
