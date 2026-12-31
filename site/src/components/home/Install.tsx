// The install command with its two systems. landing/install.ts starts on the visitor's system and copies it.
// Used twice on the home page, so each copy needs its own radio group name.

// The same commands as docs/install.md.
const commands = [
  { os: "windows", name: "Windows", command: "irm https://parallax.dino.icu/install.ps1 | iex" },
  { os: "unix", name: "macOS and Linux", command: "curl -fsSL https://parallax.dino.icu/install.sh | sh" },
];

export default function Install({ group }: { group: string }) {
  return (
    <div className="install" data-install>
      <fieldset className="flex gap-5">
        <legend className="sr-only">Your system</legend>
        {commands.map(({ os, name }, i) => (
          <label key={os} className="install-tab">
            <input type="radio" name={group} value={os} defaultChecked={i === 0} className="sr-only" />
            {name}
          </label>
        ))}
      </fieldset>
      {commands.map(({ os, command }) => (
        <div key={os} data-os={os} className="install-box">
          <code>{command}</code>
          <button type="button" data-copy={command} aria-label={`Copy the ${os === "windows" ? "Windows" : "macOS and Linux"} install command`}>
            Copy
          </button>
        </div>
      ))}
      <p className="sr-only" role="status" data-copy-status />
    </div>
  );
}
