// The bar that floats in once the hero has scrolled away. landing/topbar.ts shows it and marks the section in view.
import Logo from "../Logo";

const links = [
  ["how", "How it counts"],
  ["day", "You and the agent"],
  ["privacy", "Privacy"],
  ["questions", "Questions"],
];

export default function Topbar() {
  return (
    <nav className="topbar" aria-label="Page" data-topbar>
      <a className="topbar-brand" href="#what" aria-label="Back to the top">
        <Logo className="w-8" />
      </a>
      <ul>
        {links.map(([id, name]) => (
          <li key={id}>
            <a href={`#${id}`} data-section={id}>{name}</a>
          </li>
        ))}
        <li>
          <a href="/docs/">Docs</a>
        </li>
      </ul>
      <a className="topbar-signin" href="/auth/login?next=%2Fapp%2F">Sign in</a>
      <a className="topbar-install" href="#start">Install</a>
    </nav>
  );
}
