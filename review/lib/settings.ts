import type { Settings, SettingsForm } from "./types";

/** What the server takes back: the settings without what only it decides. */
export const settingsForm = (s: Settings): SettingsForm => ({
  name: s.name, about: s.about, second_look: s.second_look, second_look_hours: s.second_look_hours, second_look_one_in: s.second_look_one_in,
  appeal_days: s.appeal_days, checks_off: s.checks.filter((c) => !c.on).map((c) => c.id), replies: s.replies,
});
