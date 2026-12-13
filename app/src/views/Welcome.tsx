import { addProject } from "../components/Sidebar";
import { Filo } from "../components/Sprite";

const STEPS = [
  ["Adicione um projeto", "Escolha uma pasta com um repositório git."],
  ["Crie uma tarefa", "Descreva o que quer; o agente trabalha numa branch separada."],
  ["Responda quando acender", "Quando um agente precisar de você, a corda da lira fica âmbar."],
];

export function Welcome() {
  return (
    <main style={{ flex: 1, display: "flex", overflow: "auto", padding: 32 }}>
      <div style={{ width: 560, maxWidth: "100%", margin: "auto", display: "flex", flexDirection: "column", alignItems: "center", gap: 28, textAlign: "center" }}>
        <Filo pose="sing" scale={6} />
        <div>
          <h1 style={{ fontSize: 40, fontWeight: 600, letterSpacing: "-.035em", lineHeight: 1.1 }}>Bem-vindo ao Orpheus</h1>
          <p className="muted" style={{ marginTop: 12, fontSize: 16 }}>
            Cada tarefa ganha um agente e um git worktree só dela. Você acompanha pelo board e só entra quando for a sua vez.
          </p>
        </div>
        <div style={{ width: "100%", display: "flex", flexDirection: "column", gap: 16, padding: 20, border: "1px solid var(--line)", borderRadius: 14, background: "var(--s1)" }}>
          {STEPS.map(([title, text], i) => (
            <div key={title} className="step">
              <span className="stepn" style={i === 0 ? { borderColor: "var(--text)", color: "var(--text)" } : undefined}>{i + 1}</span>
              <div>
                <strong style={{ fontWeight: 600 }}>{title}</strong>
                <div className="muted" style={{ fontSize: 13 }}>{text}</div>
              </div>
            </div>
          ))}
        </div>
        <button className="btn white" style={{ height: 40, padding: "0 18px" }} onClick={() => void addProject()}>
          Escolher pasta do projeto
        </button>
      </div>
    </main>
  );
}
