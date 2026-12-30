// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { ParcelasDaForma } from "./ParcelasDaForma";

vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
afterEach(cleanup);

it("lista as parcelas só para leitura e deixa mudar o 1º vencimento", () => {
  const onChange = vi.fn();
  render(
    <ParcelasDaForma
      linha={{ chave: 1, forma_id: 4, condicao_id: 12, valor: "" }}
      nome="Cartão de crédito · Visa"
      pagamento={{
        forma: "Cartão de crédito",
        valor: "100.00",
        parcelas: 2,
        a_prazo: true,
        parcelas_detalhe: [
          { numero: 1, valor: "50.00", vencimento: "2027-01-28" },
          { numero: 2, valor: "50.00", vencimento: "2027-02-28" },
        ],
      }}
      onChange={onChange}
    />,
  );

  expect(screen.getByRole("table", { name: "Parcelas de Cartão de crédito · Visa" }).textContent).toContain("2/228/02/2027");
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(screen.queryAllByRole("textbox")).toHaveLength(0);

  fireEvent.change(screen.getByLabelText("1º vencimento"), { target: { value: "2027-02-10" } });
  expect(onChange).toHaveBeenCalledWith({ primeiro_vencimento: "2027-02-10" });
});
