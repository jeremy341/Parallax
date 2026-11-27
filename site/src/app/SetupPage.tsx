import { useState } from "react";
import { Gate, Shell } from "./Shell";
import { useDashboard } from "./api";
import { Button, buttonClass } from "./ui/Button";
import { Widget } from "./ui/Widget";

export default function SetupPage() {
  const data = useDashboard();
  const [copied, setCopied] = useState(false);
  const origin = typeof window === "undefined" ? "" : window.location.origin;
  const command = `parallax install --server ${origin}`;
  return <Shell><Gate load={data}>{(dashboard) => <div className="grid max-w-4xl gap-4">
    <header><h1 className="ui-page-title">Connect a computer</h1><p className="mt-2 text-dim">Once connected, Parallax records supported activity passively. A short first session makes sure your setup is working.</p></header>
    <Widget title="1. Review collection and get the client">
      <p className="text-sm text-dim">Review the privacy policy, then build the client from this repository or use a signed release supplied by your service operator. A published installer is a release requirement; this page does not claim one is available.</p>
      <div className="flex flex-wrap gap-2"><a className={buttonClass()} href="/docs/build-from-source/">Build instructions</a><a className={buttonClass("ghost")} href="/app/privacy/">Collection controls</a></div>
    </Widget>
    <Widget title="2. Install and connect your account">
      <p className="text-sm text-dim">With the Parallax binary on your PATH, run this in a terminal on the computer you want to track. Approve only the pairing request you just started.</p>
      <pre className="overflow-x-auto rounded-xl bg-card-2 p-3 text-sm">{command}</pre>
      <div className="flex flex-wrap items-center gap-3"><Button onClick={async () => { try { await navigator.clipboard.writeText(command); setCopied(true); } catch { setCopied(false); } }}>{copied ? "Copied" : "Copy command"}</Button><span className="text-sm text-dim">Already installed? Use <code>parallax login --server {origin}</code>.</span></div>
      <p className="ui-caption !text-subtle">Use your deployed service's HTTPS address on another computer. A localhost address only works on the machine running the service.</p>
    </Widget>
    <Widget title="Upgrading an existing installation">
      <p className="text-sm text-dim">New clients protect project and file identities before recording. If your older upload chain contains readable identifiers, run <code>parallax login --from-now --server {origin}</code>. This revokes the old device and starts uploads at the current local position. Existing local files remain available to you and are not uploaded by the new pairing.</p>
    </Widget>
    <Widget title="3. Check permissions and record a short session">
      <ol className="list-inside list-decimal space-y-2 text-sm text-dim">
        <li>Run <code>parallax doctor</code> and resolve unsupported capture backends.</li>
        <li>Open a project and work in a supported editor or AI harness for a few minutes.</li>
        <li>Switch projects, then leave an agent running without working. Agent-only time should stay excluded.</li>
        <li>Open Today and compare the recording with what you did. Report unexplained time or missing activity.</li>
      </ol>
      <div className="flex flex-wrap gap-2"><a className={buttonClass("primary")} href="/app/">Open Today</a><a className={buttonClass()} href="/app/computers/">Check computers</a></div>
      <p className="text-sm">{dashboard.devices.length} connected {dashboard.devices.length === 1 ? "computer" : "computers"}; {dashboard.devices.reduce((n, d) => n + d.events, 0).toLocaleString()} events received.</p>
    </Widget>
    <Widget title="4. Keep control">
      <p className="text-sm text-dim">Pause from the tray or CLI, exclude private folders, and choose retention. Preview a specific project before sharing evidence. No evidence submission is required for your own dashboard.</p>
      <a className="text-sm underline" href="/docs/limitations/">Check known counting and platform limitations</a>
    </Widget>
  </div>}</Gate></Shell>;
}

