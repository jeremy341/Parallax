import { Gate, Shell } from "./Shell";
import { isDemo, useMe } from "./api";
import { PageHead } from "./ui/calm";
import AdminPage from "./staff/AdminPage";
import { ReviewSettings, useReviewPrograms } from "./staff/ReviewSettings";

export default function AdminRoute() {
  const account = useMe();
  return (
    <Shell staffPage="admin" account={account}>
      <Gate load={account}>
        {({ user }) => isDemo() ? <SamplePrograms /> : user.role === "admin" ? <AdminPage /> : (
          <div className="ui-widget mx-auto mt-16 max-w-[480px] items-center !p-8 text-center">
            <h1 className="ui-page-title">Nothing here</h1>
            <p className="mt-2 text-dim">This page is only available to authorized staff.</p>
          </div>
        )}
      </Gate>
    </Shell>
  );
}

/** The sample shows only the review settings: the rest of Admin needs the server. */
function SamplePrograms() {
  const [load, reload] = useReviewPrograms();
  return (
    <div className="rf-page">
      <PageHead title="Admin">Submissions and review, with sample programs.</PageHead>
      <Gate load={load}>{({ programs }) => programs.map((program) => (
        <section key={program.slug} className="ui-widget">
          <h2 className="ui-widget-title">{program.name}</h2>
          <ReviewSettings program={program} reload={reload} />
        </section>
      ))}</Gate>
    </div>
  );
}
