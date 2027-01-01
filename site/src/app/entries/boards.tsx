import AppPage from "../AppPage";
import BoardsPage from "../BoardsPage";

export default function BoardsApp() {
  return <AppPage initialPage="boards" Initial={BoardsPage} />;
}
