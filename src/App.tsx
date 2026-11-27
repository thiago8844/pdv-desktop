import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

function App() {
  return (
    <main className="flex min-h-screen flex-col items-center justify-center gap-4 p-6">
      <p className="text-2xl font-semibold">PDV ClickFinanças</p>
      <div className="flex w-full max-w-sm gap-2">
        <Input placeholder="Código de barras" autoFocus />
        <Button>Adicionar</Button>
      </div>
    </main>
  );
}

export default App;
