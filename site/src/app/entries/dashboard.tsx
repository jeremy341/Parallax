import AppPage from "../AppPage";
import DashboardPage from "../DashboardPage";

export default function DashboardApp() {
  return <AppPage initialPage="dashboard" Initial={DashboardPage} />;
}
