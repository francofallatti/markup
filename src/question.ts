const dialog = document.getElementById("question") as HTMLDialogElement;
const title = document.getElementById("question-title")!;
const detail = document.getElementById("question-detail")!;
const actions = document.getElementById("question-actions")!;

/** Muestra una pregunta. Devuelve la opción elegida, o `null` si se cancela con Esc. */
export function ask<Choice extends string>(
  heading: string,
  explanation: string,
  choices: Record<Choice, string>,
): Promise<Choice | null> {
  // Con una pregunta ya abierta, el pedido nuevo se descarta.
  if (dialog.open) return Promise.resolve(null);
  title.textContent = heading;
  detail.textContent = explanation;
  actions.replaceChildren(
    ...Object.entries<string>(choices).map(([value, label]) => {
      const button = document.createElement("button");
      button.value = value;
      button.textContent = label;
      return button;
    }),
  );
  dialog.returnValue = "";
  dialog.showModal();
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => resolve((dialog.returnValue as Choice) || null), {
      once: true,
    });
  });
}
