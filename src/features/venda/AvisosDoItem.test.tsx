// @vitest-environment jsdom
import { cleanup, render, screen, fireEvent, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AvisosDoItem } from "./AvisosDoItem";

vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
afterEach(cleanup);

describe("avisos do item da venda", () => {
  it("sem mensagem não mostra nada", () => {
    const { container } = render(<AvisosDoItem mensagens={[]} rotulo="Café" />);
    expect(container.textContent).toBe("");
  });

  it("mostra só o ! vermelho e a mensagem aparece ao passar o mouse", async () => {
    render(<AvisosDoItem mensagens={["Acima do saldo informado (2). A venda segue."]} rotulo="Café" />);
    const icone = screen.getByRole("img", { name: /Aviso sobre Café: Acima do saldo/ });
    expect(icone.textContent).toBe("!");
    expect(icone.className).toContain("bg-red-600");
    expect(screen.queryByText("Acima do saldo informado (2). A venda segue.")).toBeNull();

    fireEvent.pointerMove(icone);
    fireEvent.focus(icone);
    await waitFor(() => expect(screen.getAllByText("Acima do saldo informado (2). A venda segue.").length).toBeGreaterThan(0));
  });
});
