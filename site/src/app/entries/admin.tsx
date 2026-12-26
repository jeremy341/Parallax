import AppPage from "../AppPage";
import StaffPage from "../StaffPage";

export default function AdminApp() {
  return <AppPage initialPage="admin" Initial={StaffPage} />;
}
