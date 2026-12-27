import { Gate, Shell } from "./Shell";
import { isDemo, useMe } from "./api";
import AdminPage from "./staff/AdminPage";

export default function AdminRoute() {
  const account = useMe();
  return (
    <Shell staffPage="admin" account={account}>
      <Gate load={account}>
        {({ user }) => !isDemo() && user.role === "admin" ? <AdminPage /> : (
          <div className="ui-widget mx-auto mt-16 max-w-[480px] items-center !p-8 text-center">
            <h1 className="ui-page-title">Nothing here</h1>
            <p className="mt-2 text-dim">This page is only available to authorized staff.</p>
          </div>
        )}
      </Gate>
    </Shell>
  );
}
