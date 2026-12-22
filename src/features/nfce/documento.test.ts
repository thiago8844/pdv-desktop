import { describe, expect, it } from "vitest";

import { documentoConfere, erroDoDocumento, erroDoEmail, mascararDocumento } from "./documento";

describe("documento da nota", () => {
  it("confere CPF e CNPJ pelos dígitos verificadores", () => {
    expect(documentoConfere("529.982.247-25")).toBe(true);
    expect(documentoConfere("11.222.333/0001-81")).toBe(true);
    expect(documentoConfere("529.982.247-24")).toBe(false);
    expect(documentoConfere("111.111.111-11")).toBe(false);
    expect(documentoConfere("123")).toBe(false);
  });

  it("aplica a máscara enquanto digita", () => {
    expect(mascararDocumento("5299")).toBe("529.9");
    expect(mascararDocumento("52998224725")).toBe("529.982.247-25");
    expect(mascararDocumento("11222333000181")).toBe("11.222.333/0001-81");
    expect(mascararDocumento("52998224725999999")).toBe("52.998.224/7259-99");
  });

  it("vazio é permitido; os erros dizem o que corrigir", () => {
    expect(erroDoDocumento("")).toBeNull();
    expect(erroDoDocumento("529.982.247-25")).toBeNull();
    expect(erroDoDocumento("529.982")).toMatch(/CPF.*11 dígitos/);
    expect(erroDoDocumento("529.982.247-24")).toMatch(/não é válido/);
    expect(erroDoEmail("")).toBeNull();
    expect(erroDoEmail("a@b.com")).toBeNull();
    expect(erroDoEmail("sem-arroba")).toMatch(/e-mail/);
  });
});
