//! PDF do comprovante e da promissória, a partir das mesmas linhas da impressora térmica: uma página de 80 mm, na
//! altura que o texto pedir, em Courier (fonte que todo leitor tem, com os acentos do português).

use crate::impressora::{Alinhamento, Linha};

const LARGURA: f64 = 226.77; // 80 mm em pontos
const MARGEM: f64 = 8.0;
/// Todo caractere do Courier ocupa 0,6 do tamanho da fonte.
const PASSO: f64 = 0.6;

/// Texto em WinAnsi, com o que o PDF exige escapado. O que a fonte não tem vira "?".
fn texto_do_pdf(texto: &str) -> Vec<u8> {
    let mut saida = Vec::new();
    for c in texto.chars() {
        let byte = match c {
            '(' | ')' | '\\' => {
                saida.push(b'\\');
                c as u8
            }
            ' '..='~' | '\u{a0}'..='\u{ff}' => c as u32 as u8,
            '−' | '–' | '—' => b'-',
            _ => b'?',
        };
        saida.push(byte);
    }
    saida
}

pub fn gerar(linhas: &[Linha], colunas: usize) -> Vec<u8> {
    let corpo = (LARGURA - 2.0 * MARGEM) / (colunas.clamp(20, 80) as f64 * PASSO);
    let tamanho = |linha: &Linha| if linha.grande { corpo * 1.4 } else { corpo };
    let altura = linhas.iter().map(|l| tamanho(l) * 1.25).sum::<f64>() + 2.0 * MARGEM;

    let mut desenho = Vec::new();
    let mut y = altura - MARGEM;
    for linha in linhas {
        let tamanho = tamanho(linha);
        y -= tamanho * 1.25;
        let sobra = LARGURA - 2.0 * MARGEM - linha.texto.chars().count() as f64 * PASSO * tamanho;
        let x = MARGEM
            + match linha.alinhamento {
                Alinhamento::Centro => (sobra / 2.0).max(0.0),
                Alinhamento::Direita => sobra.max(0.0),
                _ => 0.0,
            };
        let fonte = if linha.negrito || linha.grande { "F2" } else { "F1" };
        desenho.extend(format!("BT /{fonte} {tamanho:.2} Tf {x:.2} {:.2} Td (", y + tamanho * 0.25).into_bytes());
        desenho.extend(texto_do_pdf(&linha.texto));
        desenho.extend(b") Tj ET\n");
    }

    let fonte = |nome: &str| format!("<< /Type /Font /Subtype /Type1 /BaseFont /{nome} /Encoding /WinAnsiEncoding >>").into_bytes();
    let mut conteudo = format!("<< /Length {} >>\nstream\n", desenho.len()).into_bytes();
    conteudo.extend(desenho);
    conteudo.extend(b"endstream");
    let objetos = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {LARGURA} {altura:.2}] /Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> /Contents 6 0 R >>"
        )
        .into_bytes(),
        fonte("Courier"),
        fonte("Courier-Bold"),
        conteudo,
    ];

    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut posicoes = Vec::new();
    for (indice, objeto) in objetos.iter().enumerate() {
        posicoes.push(pdf.len());
        pdf.extend(format!("{} 0 obj\n", indice + 1).into_bytes());
        pdf.extend(objeto);
        pdf.extend(b"\nendobj\n");
    }
    let tabela = pdf.len();
    pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1).into_bytes());
    for posicao in posicoes {
        pdf.extend(format!("{posicao:010} 00000 n \n").into_bytes());
    }
    pdf.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{tabela}\n%%EOF\n", objetos.len() + 1).into_bytes());
    pdf
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn gera_o_pdf_com_acentos_e_parenteses_escapados() {
        let linha = |texto: &str| Linha { texto: texto.into(), ..Linha::default() };
        let pdf = gerar(&[linha("Acréscimos (R$)"), linha("Obrigado pela preferência!")], 48);
        assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
        let procurado: &[u8] = b"Acr\xe9scimos \\(R$\\)";
        assert!(pdf.windows(procurado.len()).any(|janela| janela == procurado));
        if let Ok(destino) = std::env::var("PDV_PDF_DE_AMOSTRA") {
            std::fs::write(destino, pdf).unwrap();
        }
    }
}
