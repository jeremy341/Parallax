// Parallax Review, at /programs/: a program's reviewers and leads work here, apart from the tracker.
import { useCallback, useEffect, useState } from "react";
import { isDemo, useLocation, type Load } from "../api";
import HatchDefs from "../../components/HatchDefs";
import "../app-ui.css";
import { problem, read, Refused } from "./api";
import { Developers } from "./Developers";
import { InviteScreen, MakeProgram, SignedOut } from "./Entry";
import { Header } from "./Header";
import { parseRoute, type Route } from "./logic";
import { Loaded } from "./parts";
import { Queue } from "./Queue";
import { SettingsView } from "./Settings";
import { Team } from "./Team";
import type { Home, Program } from "./types";
import { Workspace } from "./Workspace";
import "./review.css";
import "./programs.css";

/** Who is signed in and what they work on. `refresh` resolves once the new answer is shown. */
function useHome() {
  const [load, setLoad] = useState<Load<Home>>({ state: "loading" });
  const refresh = useCallback(() => read<Home>("/api/programs").then(
    (data) => setLoad({ state: "ready", data }),
    (error) => setLoad(error instanceof Refused && error.status === 401 ? { state: "signed-out" } : { state: "error", message: problem(error) }),
  ), []);
  useEffect(() => { void refresh(); }, [refresh]);
  return [load, refresh] as const;
}

export default function ProgramsApp() {
  const location = useLocation("/programs/");
  const route = parseRoute(location);
  const [home, refresh] = useHome();
  const demo = isDemo(location);
  return (
    <div className="app-ui programs min-h-screen bg-canvas text-ink">
      <HatchDefs />
      {demo && <aside className="app-demo-banner" aria-label="About this data">Sample data. Nothing here is real or saved.</aside>}
      {home.state === "signed-out" ? <SignedOut invite={route.invite !== null} />
        : home.state === "ready" ? <SignedIn home={home.data} location={location} route={route} refresh={refresh} />
        : <main id="what" className="pr-main"><Loaded load={home} retry={() => void refresh()}>{() => null}</Loaded></main>}
    </div>
  );
}

function SignedIn({ home, location, route, refresh }: { home: Home; location: string; route: Route; refresh: () => Promise<void> }) {
  const invite = route.invite;
  const program = invite ? undefined : home.programs.find((p) => p.slug === route.program) ?? (route.program ? undefined : home.programs[0]);
  const making = !invite && (route.view === "new" || (!route.program && !home.programs.length));
  useEffect(() => {
    const view = { queue: "Queue", submission: "Submission", team: "Team", settings: "Checks & replies", developers: "Developers", new: "New program" }[route.view];
    document.title = program && !making ? `${view} · ${program.name} · Parallax Review` : "Parallax Review";
  }, [program?.name, making, route.view]);
  return <>
    <Header home={home} program={making ? undefined : program} location={location} view={route.view} invite={!!invite} />
    <main id="what" className="pr-main" data-wide={route.view === "submission" || undefined}>
      {invite ? <InviteScreen code={invite} csrf={home.csrf} location={location} refresh={refresh} />
        : making ? <MakeProgram home={home} location={location} refresh={refresh} />
        : !program ? <Missing text="It may have been removed, or this account is not a member." />
        : <Page key={program.slug} home={home} program={program} location={location} route={route} refresh={refresh} />}
    </main>
  </>;
}

function Page({ home, program, location, route, refresh }: { home: Home; program: Program; location: string; route: Route; refresh: () => Promise<void> }) {
  const common = { program, csrf: home.csrf };
  if (route.view === "submission" && route.id) return <Workspace key={route.id} id={route.id} account={home.user.username} location={location} route={route} {...common} />;
  if (route.view === "team") return <Team location={location} refresh={refresh} {...common} />;
  if (route.view === "settings" || route.view === "developers") {
    if (program.role !== "lead") return <Missing text="Only leads of this program can open this." />;
    return route.view === "settings" ? <SettingsView refresh={refresh} {...common} /> : <Developers {...common} />;
  }
  return <Queue location={location} route={route} {...common} />;
}

function Missing({ text }: { text: string }) {
  return (
    <section className="ui-widget">
      <h1 className="ui-widget-title">Nothing here</h1>
      <p className="text-dim">{text}</p>
    </section>
  );
}
