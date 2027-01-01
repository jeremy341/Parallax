// Linking a Slack account to this one, by a code typed into Slack.
import { useState } from "react";
import { change, said, useOwn } from "./own";
import { sampleSlack } from "./settings-sample";
import { Button } from "./ui/Button";

interface Status { available: boolean; linked: string | null; daily: boolean; daily_hour: number }

export function SlackSettings({ csrf }: { csrf: string }) {
  const { data, failed, reload } = useOwn<Status>("/api/app/slack", sampleSlack);
  const [problem, setProblem] = useState("");
  const [code, setCode] = useState<{ code: string; minutes: number }>();

  async function send<T>(path: string, body: object = {}) {
    setProblem("");
    try {
      return await change<T>(path, { ...body, csrf });
    } catch (error) {
      setProblem(said(error));
    }
  }

  if (failed) return <p className="ui-caption" role="alert">Couldn't load your Slack settings.</p>;
  if (!data) return <p className="ui-caption">Loading…</p>;
  if (!data.available && !data.linked) return <p className="ui-caption">This server has no Slack app set up.</p>;
  return <div className="grid justify-items-start gap-2">
    {data.linked ? <>
      <p>Linked to the Slack account <span className="ui-mono">{data.linked}</span>. Type <span className="ui-mono">/parallax</span> there to see today and your goals. Only you see the answer.</p>
      <label className="flex items-center gap-2">
        <input type="checkbox" checked={data.daily} onChange={event => void send("/api/app/slack/daily", { on: event.target.checked }).then(reload)} />
        Send me an evening summary after {data.daily_hour}:00, on days with counted time
      </label>
      <Button size="sm" onClick={() => void send("/api/app/slack/unlink").then(() => { setCode(undefined); reload(); })}>Unlink</Button>
    </> : <>
      <Button onClick={() => void send<{ code: string; minutes: number }>("/api/app/slack/code").then(setCode)}>Make a link code</Button>
      {code && <>
        <p>In Slack, type <span className="ui-mono">/parallax link {code.code}</span></p>
        <p className="ui-caption">It works once, for {code.minutes} minutes. Don't give it to anyone: their Slack account would see your time.</p>
        <Button size="sm" variant="ghost" onClick={reload}>I've typed it</Button>
      </>}
    </>}
    {problem && <p className="ui-caption" role="alert">{problem}</p>}
  </div>;
}
