import { runPolicy, validateAuthoredScenario } from "../api.js";
import { studioState } from "../state.js";
import type { ScenarioBundle } from "../types.js";

export function setupScenarioAuthoring(onPlanLoaded: () => void): void {
  const editor = document.getElementById("scenario-editor") as HTMLTextAreaElement;
  const statusBox = document.getElementById("author-validation-status") as HTMLElement;
  const btnLoad = document.getElementById("btn-load-into-editor") as HTMLButtonElement;
  const btnValidate = document.getElementById("btn-validate-authored") as HTMLButtonElement;
  const btnRun = document.getElementById("btn-run-authored") as HTMLButtonElement;

  const loadActive = (): void => {
    if (studioState.scenario) {
      editor.value = JSON.stringify(studioState.scenario, null, 2);
      statusBox.textContent = `Loaded active scenario '${studioState.scenario.scenario_id}' (${studioState.scenario.flights.length} flights).`;
    }
  };

  btnLoad.addEventListener("click", loadActive);

  btnValidate.addEventListener("click", async () => {
    try {
      const res = await validateAuthoredScenario(editor.value);
      statusBox.innerHTML = `<span class="pill pill-ok">VALID</span> scenario=${res.scenario_id} · flights=${res.flights} · connections=${res.connections} · sha256=${res.input_sha256.slice(0, 16)}...`;
    } catch (err) {
      statusBox.innerHTML = `<span class="pill pill-fail">REJECTED</span> ${(err as Error).message}`;
    }
  });

  btnRun.addEventListener("click", async () => {
    try {
      const parsed = JSON.parse(editor.value) as ScenarioBundle;
      const res = await runPolicy(null, studioState.policy, parsed);
      studioState.scenario = res.scenario;
      studioState.plan = res.plan;
      studioState.verification = res.verification;
      statusBox.innerHTML = `<span class="pill pill-ok">REHEARSED &amp; VERIFIED</span> policy=${res.plan.policy} · completed=${res.plan.metrics.completed_arrivals + res.plan.metrics.completed_departures}`;
      onPlanLoaded();
    } catch (err) {
      statusBox.innerHTML = `<span class="pill pill-fail">ERROR</span> ${(err as Error).message}`;
    }
  });
}
