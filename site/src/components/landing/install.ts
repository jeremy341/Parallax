// The hero's install command: start on the visitor's system, and copy it.
const install = document.querySelector<HTMLElement>("[data-install]");
if (install) {
  const agent = navigator.userAgent;
  const unix = install.querySelector<HTMLInputElement>('input[value="unix"]');
  if (unix && /Mac|Linux|X11/i.test(agent) && !/Win|Android|iPhone|iPad/i.test(agent)) unix.checked = true;

  const status = install.querySelector<HTMLElement>("[data-copy-status]");
  for (const button of install.querySelectorAll<HTMLButtonElement>("[data-copy]")) {
    let timer: number | undefined;
    button.addEventListener("click", async () => {
      let copied = true;
      try {
        await navigator.clipboard.writeText(button.dataset.copy!);
      } catch {
        copied = false;
        const code = button.parentElement?.querySelector("code");
        if (code) getSelection()?.selectAllChildren(code);
      }
      button.textContent = copied ? "Copied" : "Selected";
      if (status) status.textContent = copied ? "Install command copied." : "Copying is blocked. The command is selected.";
      clearTimeout(timer);
      timer = window.setTimeout(() => {
        button.textContent = "Copy";
        if (status) status.textContent = "";
      }, 1800);
    });
  }
}
