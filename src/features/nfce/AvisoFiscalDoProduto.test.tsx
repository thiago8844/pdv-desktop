// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { AvisoFiscalDoProduto } from "./AvisoFiscalDoProduto";

afterEach(cleanup);

const incompletos = [{ id: 12, nome: "Café", problemas: ["Sem código NCM.", "Sem origem da mercadoria."] }];

describe("aviso fiscal do produto", () => {
  it("lista o que falta no produto incompleto", () => {
    render(<AvisoFiscalDoProduto produto={12} incompletos={incompletos} />);
    expect(screen.getByRole("status").textContent).toContain("Sem código NCM. Sem origem da mercadoria.");
    expect(screen.getByRole("status").textContent).toContain("A venda segue");
  });

  it("não mostra nada para produto em ordem", () => {
    const { container } = render(<AvisoFiscalDoProduto produto={99} incompletos={incompletos} />);
    expect(container.textContent).toBe("");
  });
});
