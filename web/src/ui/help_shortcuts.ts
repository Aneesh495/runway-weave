export function installKeyboardShortcuts(handlers: {
  onTogglePlay: () => void;
  onStepForward: () => void;
  onStepBackward: () => void;
  onSwitchTab: (tabName: string) => void;
  onFocusFilter: () => void;
}): void {
  window.addEventListener("keydown", (ev) => {
    const tag = (ev.target as HTMLElement | null)?.tagName ?? "";
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
      if (ev.key === "Escape") {
        (ev.target as HTMLElement).blur();
      }
      return;
    }
    switch (ev.key) {
      case " ":
        ev.preventDefault();
        handlers.onTogglePlay();
        break;
      case "ArrowRight":
      case "l":
        handlers.onStepForward();
        break;
      case "ArrowLeft":
      case "h":
        handlers.onStepBackward();
        break;
      case "/":
        ev.preventDefault();
        handlers.onFocusFilter();
        break;
      case "1":
        handlers.onSwitchTab("operations");
        break;
      case "2":
        handlers.onSwitchTab("compare");
        break;
      case "3":
        handlers.onSwitchTab("pax-tails");
        break;
      case "4":
        handlers.onSwitchTab("verifier");
        break;
      case "5":
        handlers.onSwitchTab("authoring");
        break;
    }
  });
}
