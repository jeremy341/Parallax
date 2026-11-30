import { Gate, Shell } from "./Shell";
import { isDemo, useMe } from "./api";
import { WorkspaceFrame } from "./WorkspaceFrame";
import AdminPage from "./staff/AdminPage";

type Section = "admin" | "review";

export default function StaffPage({ section }: { section: Section }) {
  const account = useMe();
  return (
    <Shell staffPage={section} account={account}>
      <Gate load={account}>
        {({ user }) => {
          const allowed = !isDemo() && (user?.role === "admin" || (section === "review" && user?.role === "reviewer"));
          if (allowed && section === "admin") return <AdminPage />;
          return allowed ? <WorkspaceFrame title={section === "admin" ? "Admin" : "Review"} src={`/${section}`} /> : (
            <div className="ui-widget mx-auto mt-16 max-w-[480px] items-center !p-8 text-center">
              <h1 className="ui-page-title">Nothing here</h1>
              <p className="mt-2 text-dim">This page is only available to authorized staff.</p>
            </div>
          );
        }}
      </Gate>
    </Shell>
  );
}
