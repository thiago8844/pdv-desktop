import { describe, expect, it } from "vitest";

import { esquemaDaNfce, paraDados, paraFormulario } from "./esquema";

const base = { ativo: true, serie: "1", proximo_numero: "500", csc_id: "1", csc: "" };
const mensagens = (dados: typeof base, cscJaGuardado = true) => {
  const resultado = esquemaDaNfce(cscJaGuardado).safeParse(dados);
  return resultado.success ? [] : resultado.error.issues.map((problema) => problema.message);
};

describe("configuração da NFC-e", () => {
  it("aceita a configuração completa, com o CSC em branco quando já está guardado", () => {
    expect(mensagens(base)).toEqual([]);
  });

  it("exige série, número, ID do CSC e, se ainda não houver, o CSC", () => {
    expect(mensagens({ ...base, serie: "", proximo_numero: "", csc_id: "" }, false)).toEqual([
      "Informe a série da NFC-e.",
      "Informe o próximo número da NFC-e.",
      "Informe o ID do CSC da NFC-e.",
      "Informe o CSC da NFC-e (pegue no portal da SEFAZ do seu estado).",
    ]);
  });

  it("confere os limites e o formato dos números", () => {
    expect(mensagens({ ...base, serie: "1000" })).toEqual(["Série: informe de 1 a 999."]);
    expect(mensagens({ ...base, proximo_numero: "12a" })).toEqual(["Próximo número: use apenas números."]);
    expect(mensagens({ ...base, proximo_numero: "0" })).toEqual(["Próximo número: informe de 1 a 999.999.999."]);
    expect(mensagens({ ...base, csc_id: "12345678901" })).toEqual(["O ID do CSC pode ter no máximo 10 caracteres."]);
  });

  it("desligada, só o interruptor importa", () => {
    expect(mensagens({ ativo: false, serie: "", proximo_numero: "", csc_id: "", csc: "" }, false)).toEqual([]);
  });

  it("converte entre o formulário e o que vai ao servidor, sem trazer o CSC de volta", () => {
    const formulario = paraFormulario({ ativo: true, serie: 2, proximo_numero: 15, csc_id: "3", csc_final: "1234" } as never);
    expect(formulario).toEqual({ ativo: true, serie: "2", proximo_numero: "15", csc_id: "3", csc: "" });
    expect(paraDados({ ...formulario, csc: " NOVO " })).toEqual({ ativo: true, serie: 2, proximo_numero: 15, csc_id: "3", csc: "NOVO" });
    expect(paraDados(formulario).csc).toBeNull();
  });
});
