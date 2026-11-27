import { describe, expect, it } from "vitest";

import type { ConfiguracaoPdv } from "@/lib/comandos";

import { CENTRO_DO_PDV, esquemaConfiguracao, paraConfiguracao, paraFormulario } from "./esquema";

const exemplo: ConfiguracaoPdv = {
  centro_custo_id: 1,
  plano_contas_id: 40,
  comprovante: "CLIQUE",
  nota_promissoria: "DESATIVADO",
  nfce: "nfc_perguntar",
  caixa: { codigo: "principal", nome: "Caixa 2", centro_custo_id: null, serie_nfce: 2, numero_nfce: 15 },
  operacao: {
    modo_busca: "autocomplete",
    validar_estoque: true,
    controlar_caixa: true,
    turnos_habilitados: true,
    turnos: [
      { nome: "Manhã", inicio: "08:00", fim: "12:00" },
      { nome: "Tarde", inicio: "12:00", fim: "18:00" },
    ],
    permitir_sangria: true,
    permitir_suprimento: true,
    exigir_motivo_movimentacao: true,
    conferencia_cega: false,
    exigir_justificativa_diferenca: true,
    alerta_saldo_maximo: null,
    exigir_cliente: false,
    exigir_cliente_saldo_aberto: false,
    permitir_venda_prazo: true,
    permitir_alterar_preco: true,
    permitir_desconto: true,
    desconto_maximo_percentual: "10",
    permitir_troco: true,
    permitir_cupons_espera: true,
    operador_pode_cancelar: false,
  },
};

describe("configurações do PDV", () => {
  it("aceita a configuração completa e a devolve no formato do núcleo", () => {
    const formulario = paraFormulario(exemplo);

    expect(esquemaConfiguracao.safeParse(formulario).success).toBe(true);
    expect(paraConfiguracao(formulario)).toEqual(exemplo);
  });

  it("exige centro de custo e plano de contas", () => {
    const formulario = paraFormulario(exemplo);
    formulario.plano_contas_id = "";

    const resultado = esquemaConfiguracao.safeParse(formulario);

    expect(resultado.success).toBe(false);
    expect(resultado.error?.issues[0]?.message).toContain("plano de contas");
  });

  it("recusa turnos com horários iguais ou nomes repetidos", () => {
    const iguais = paraFormulario(exemplo);
    iguais.operacao.turnos[0].fim = "08:00";
    expect(esquemaConfiguracao.safeParse(iguais).success).toBe(false);

    const repetidos = paraFormulario(exemplo);
    repetidos.operacao.turnos[1].nome = "Manhã";
    expect(esquemaConfiguracao.safeParse(repetidos).success).toBe(false);
  });

  it("confere série, número e limite de desconto", () => {
    const serie = paraFormulario(exemplo);
    serie.caixa.serie_nfce = "1000";
    expect(esquemaConfiguracao.safeParse(serie).success).toBe(false);

    const desconto = paraFormulario(exemplo);
    desconto.operacao.desconto_maximo_percentual = "120";
    expect(esquemaConfiguracao.safeParse(desconto).success).toBe(false);
  });

  it("converte campos vazios em nulo e o centro do PDV em nulo no caixa", () => {
    const formulario = paraFormulario(exemplo);
    formulario.caixa.serie_nfce = "";
    formulario.caixa.numero_nfce = "";
    formulario.caixa.centro_custo_id = CENTRO_DO_PDV;

    const configuracao = paraConfiguracao(formulario);

    expect(configuracao.caixa.serie_nfce).toBeNull();
    expect(configuracao.caixa.numero_nfce).toBeNull();
    expect(configuracao.caixa.centro_custo_id).toBeNull();
    expect(configuracao.operacao.alerta_saldo_maximo).toBeNull();
  });
});
