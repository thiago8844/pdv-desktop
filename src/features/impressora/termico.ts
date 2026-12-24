import type { LinhaTermica } from "@/lib/comandos";
import { centavosDe, emReais } from "@/features/venda/calculos";
import type { ReciboDaVenda } from "@/features/venda/Comprovante";
import { parcelasDaPromissoria } from "@/features/venda/NotaPromissoria";

// Texto para a impressora térmica: tudo em colunas de largura fixa, já com os valores alinhados à direita.

const dinheiro = (texto: string) => emReais(centavosDe(texto)).replace(/\s/g, " ");
const unitario = (texto: string) => Number(texto).toLocaleString("pt-BR", { minimumFractionDigits: 2, maximumFractionDigits: 5 });
const quantidade = (texto: string) => Number(texto).toLocaleString("pt-BR", { maximumFractionDigits: 3 });

/** Quebra o texto em linhas de até `colunas` caracteres, nas palavras; palavra maior que a linha é cortada. */
export function quebrar(texto: string, colunas: number): string[] {
  const linhas: string[] = [];
  let atual = "";
  for (const palavra of texto.split(/\s+/).filter(Boolean)) {
    let resto = palavra;
    while (resto.length > colunas) {
      if (atual) {
        linhas.push(atual);
        atual = "";
      }
      linhas.push(resto.slice(0, colunas));
      resto = resto.slice(colunas);
    }
    if (!atual) atual = resto;
    else if (atual.length + 1 + resto.length <= colunas) atual += ` ${resto}`;
    else {
      linhas.push(atual);
      atual = resto;
    }
  }
  if (atual) linhas.push(atual);
  return linhas.length > 0 ? linhas : [""];
}

/** Esquerda e direita na mesma linha. Se não couber, o lado esquerdo é cortado (o direito, o valor, nunca). */
export function duasColunas(esquerda: string, direita: string, colunas: number): string {
  const espaco = Math.max(colunas - direita.length - 1, 0);
  const corte = esquerda.length > espaco ? esquerda.slice(0, espaco) : esquerda;
  return corte + " ".repeat(Math.max(colunas - corte.length - direita.length, 1)) + direita;
}

const centro = (texto: string, negrito = false, grande = false): LinhaTermica => ({ texto, alinhamento: "centro", negrito, grande });
const normal = (texto: string, negrito = false): LinhaTermica => ({ texto, negrito });
const separador = (colunas: number): LinhaTermica => normal("-".repeat(colunas));
const quebradas = (texto: string, colunas: number, negrito = false) => quebrar(texto, colunas).map((parte) => normal(parte, negrito));

export function linhasDoComprovante(recibo: ReciboDaVenda, colunas: number): LinhaTermica[] {
  const instante = new Date(recibo.ocorrido_em);
  const linhas: LinhaTermica[] = [];
  if (recibo.empresa) linhas.push(...quebrar(recibo.empresa, colunas).map((parte) => centro(parte, true)));
  if (recibo.documento) linhas.push(centro(`CNPJ ${recibo.documento}`));
  linhas.push(centro("COMPROVANTE DE VENDA"), centro("Não é documento fiscal"), separador(colunas));
  linhas.push(
    normal(
      `Venda nº ${recibo.numero_local} · ${instante.toLocaleDateString("pt-BR")} ${instante.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" })}`,
    ),
    normal(`Operador: ${recibo.operador}`),
  );
  if (recibo.vendedor) linhas.push(normal(`Vendedor: ${recibo.vendedor}`));
  if (recibo.cliente) linhas.push(...quebradas(`Cliente: ${recibo.cliente}`, colunas));
  linhas.push(separador(colunas));

  for (const item of recibo.itens) {
    linhas.push(...quebradas(item.nome, colunas));
    const bruto = (Number(item.subtotal) + Number(item.desconto)).toFixed(2);
    linhas.push(normal(duasColunas(`${quantidade(item.quantidade)} ${item.unidade ?? ""} x ${unitario(item.valor_unitario)}`.replace(/\s+/g, " "), dinheiro(bruto), colunas)));
    if (Number(item.desconto) > 0) linhas.push(normal(duasColunas("  desconto", `- ${dinheiro(item.desconto)}`, colunas)));
  }

  linhas.push(separador(colunas), normal(duasColunas("Itens", dinheiro(recibo.bruto), colunas)));
  if (Number(recibo.descontos) > 0) linhas.push(normal(duasColunas("Descontos", `- ${dinheiro(recibo.descontos)}`, colunas)));
  if (Number(recibo.acrescimos) > 0) linhas.push(normal(duasColunas("Acréscimos", dinheiro(recibo.acrescimos), colunas)));
  linhas.push(normal(duasColunas("TOTAL", dinheiro(recibo.total), colunas), true), separador(colunas));

  for (const pagamento of recibo.pagamentos) {
    const nome = `${pagamento.forma}${pagamento.parcelas > 1 ? ` ${pagamento.parcelas}x` : ""}${pagamento.a_prazo ? " (a receber)" : ""}`;
    linhas.push(normal(duasColunas(nome, dinheiro(pagamento.valor), colunas)));
  }
  if (recibo.entregue !== null && recibo.troco !== null) {
    linhas.push(normal(duasColunas("Dinheiro recebido", dinheiro(recibo.entregue), colunas)));
    linhas.push(normal(duasColunas("Troco", dinheiro(recibo.troco), colunas), true));
  }
  if (recibo.observacao) linhas.push(...quebradas(`Obs.: ${recibo.observacao}`, colunas));
  linhas.push(normal(""), centro("Obrigado pela preferência!"));
  return linhas;
}

export function linhasDaPromissoria(recibo: ReciboDaVenda, colunas: number): LinhaTermica[] {
  const parcelas = parcelasDaPromissoria(recibo);
  const total = parcelas.reduce((soma, parcela) => soma + centavosDe(parcela.valor), 0n);
  const data = (iso: string) => iso.split("-").reverse().join("/");
  const linhas: LinhaTermica[] = [];
  if (recibo.empresa) linhas.push(...quebrar(recibo.empresa, colunas).map((parte) => centro(parte, true)));
  if (recibo.documento) linhas.push(centro(`CNPJ ${recibo.documento}`));
  linhas.push(centro("NOTA PROMISSÓRIA", true), centro(`Venda nº ${recibo.numero_local}`), separador(colunas));
  linhas.push(normal(duasColunas("Valor", emReais(total).replace(/\s/g, " "), colunas), true));
  for (const parcela of parcelas) {
    linhas.push(normal(duasColunas(`Parcela ${parcela.numero}/${parcelas.length} venc. ${data(parcela.vencimento)}`, dinheiro(parcela.valor), colunas)));
  }
  linhas.push(separador(colunas));
  linhas.push(
    ...quebradas(
      `Pagarei por esta única via de NOTA PROMISSÓRIA a ${recibo.empresa ?? "o credor"}${recibo.documento ? `, CNPJ ${recibo.documento},` : ""} ou à sua ordem, nos vencimentos acima, a quantia de ${emReais(total).replace(/\s/g, " ")} em moeda corrente nacional, referente à venda nº ${recibo.numero_local}.`,
      colunas,
    ),
    normal(`Emitida em ${new Date(recibo.ocorrido_em).toLocaleDateString("pt-BR")}.`),
    normal(""),
    ...quebradas(`Devedor: ${recibo.cliente ?? "_".repeat(Math.max(colunas - 10, 8))}`, colunas),
    normal(`CPF/CNPJ: ${recibo.clienteDocumento ?? "_".repeat(Math.max(colunas - 11, 8))}`),
    normal(""),
    normal(""),
    centro("_".repeat(Math.min(colunas, 30))),
    centro("Assinatura do devedor"),
  );
  return linhas;
}

/** Venda com dinheiro: a gaveta abre quando a configuração manda. */
export function deveAbrirAGaveta(quando: "nunca" | "dinheiro" | "sempre", recibo: { entregue: string | null }): boolean {
  if (quando === "sempre") return true;
  return quando === "dinheiro" && recibo.entregue !== null;
}
