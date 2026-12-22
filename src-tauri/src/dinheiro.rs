//! Dinheiro e quantidade como inteiros, para as contas fecharem ao centavo como no servidor.

/// Lê um número decimal não negativo, com vírgula ou ponto, e devolve-o multiplicado por 10^casas.
/// Recusa mais casas do que as permitidas (zeros à direita são aceitos: o catálogo traz `45.90000`).
pub fn escalado(texto: &str, casas: u32) -> Option<i64> {
    let limpo = texto.trim().replace(',', ".");
    let (inteiro, fracao) = limpo.split_once('.').unwrap_or((&limpo, ""));
    if (inteiro.is_empty() && fracao.is_empty())
        || !inteiro.chars().chain(fracao.chars()).all(|c| c.is_ascii_digit())
        || inteiro.len() > 9
    {
        return None;
    }
    let casas = casas as usize;
    if fracao.len() > casas && fracao[casas..].chars().any(|c| c != '0') {
        return None;
    }
    let fracao = format!("{:0<casas$}", &fracao[..fracao.len().min(casas)]);
    let inteiro: i64 = if inteiro.is_empty() { 0 } else { inteiro.parse().ok()? };
    let fracao: i64 = if fracao.is_empty() { 0 } else { fracao.parse().ok()? };
    Some(inteiro * 10_i64.pow(casas as u32) + fracao)
}

/// Divisão com arredondamento para o mais próximo (metade para cima), para valores não negativos.
pub fn dividir(numerador: i128, denominador: i128) -> i64 {
    ((numerador * 2 + denominador) / (2 * denominador)) as i64
}

/// Centavos como texto decimal com ponto ("12.30"), com sinal quando negativo.
pub fn reais(centavos: i64) -> String {
    let sinal = if centavos < 0 { "-" } else { "" };
    let centavos = centavos.unsigned_abs();
    format!("{sinal}{}.{:02}", centavos / 100, centavos % 100)
}
