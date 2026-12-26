import AppPage from "../AppPage";
import SettingsPage from "../SettingsPage";

export default function SettingsApp() {
  return <AppPage initialPage="settings" Initial={SettingsPage} />;
}
