// Today's counted time by computer, from the day's own stretches. Counted time is counted once across computers, so
// each stretch belongs to one of them and the rows add up to the day. Longer ranges would need the server to say.
import { replayHref, useLoad } from "./api";
import { byComputer, type ReplayDay } from "./replay";
import { sampleDay } from "./sample";
import { navigateWithinApp } from "./Shell";
import { SeriesList } from "./ui/calm";
import { Widget } from "./ui/Widget";

/** `linked` is how many computers the account has. With one, there is nothing to set beside each other. */
export function ComputerTime({ linked }: { linked: number }) {
  const load = useLoad<ReplayDay>("/api/app/replay", () => sampleDay(new URLSearchParams(window.location.search)));
  if (load.state === "error") return <Widget title="Counted today, by computer"><p className="ui-caption" role="alert">Couldn't load today's time.</p></Widget>;
  if (load.state !== "ready") return null;
  const rows = byComputer(load.data);
  if (linked < 2 && rows.length < 2) return null;
  return (
    <Widget title="Counted today, by computer" actions={<a className="ui-link" href={replayHref(load.data.date)} onClick={navigateWithinApp}>Open the day</a>}>
      <SeriesList share rows={rows} empty="Nothing counted today." />
    </Widget>
  );
}
