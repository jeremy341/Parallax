import { Gate, Shell } from "./Shell";
import { isDemo, useLocation, useMe } from "./api";
import { WorkspaceFrame } from "./WorkspaceFrame";
import { Widget } from "./ui/Widget";

export default function SettingsPage() {
  const account = useMe();
  const location = useLocation();
  const hash = new URL(location, "http://parallax.local").hash;

  return (
    <Shell settingsPage account={account}>
      <Gate load={account}>
        {() => isDemo(location) ? (
          <div className="grid w-full max-w-[760px] gap-3">
            <h1 className="ui-page-title">Settings</h1>
            <Widget title="Account settings">
              <p className="text-sm text-dim">Sign in to manage your profile, privacy, projects, connected computers, and data.</p>
              <a className="mt-3 inline-block text-sm underline underline-offset-4" href="/auth/login?next=%2Fapp%2Fsettings%2F">Sign in</a>
            </Widget>
          </div>
        ) : <WorkspaceFrame title="Settings" src={`/settings${hash}`} />}
      </Gate>
    </Shell>
  );
}
