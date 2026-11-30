import { Gate, navigateWithinApp, Shell } from "./Shell";
import { isDemo, useLocation, useMe } from "./api";
import { buttonClass } from "./ui/Button";
import { Widget } from "./ui/Widget";
import "./settings-ui.css";

export default function ProfilePage() {
  const account = useMe();
  const demo = isDemo(useLocation());

  return (
    <Shell profilePage account={account}>
      <Gate load={account}>
        {({ user }) => {
          const name = user.display_name ?? user.username;
          return (
            <div className="profile-page">
              <header className="settings-page-header">
                <h1 className="ui-page-title">Your profile</h1>
                <p className="ui-caption">Preview how your profile appears and manage its visibility.</p>
              </header>
              <Widget title="Public profile preview" meta="Your display name and username identify your profile on Parallax." actions={!demo && (
                <a className={buttonClass("quiet") + " min-h-11"} href="/app/settings/#profile" onClick={navigateWithinApp}>Edit profile</a>
              )}>
                <div className="grid min-w-0 gap-4 lg:grid-cols-[minmax(0,1.15fr)_minmax(240px,.85fr)]">
                  <section aria-label="Profile preview" className="grid min-w-0 content-start gap-4 rounded-[var(--radius-widget)] border border-line bg-coal p-4 sm:p-6">
                    <div className="flex min-w-0 flex-wrap items-start justify-between gap-4">
                      <div className="flex min-w-0 items-center gap-4">
                        <div aria-hidden="true" className="grid size-16 shrink-0 place-items-center overflow-hidden rounded-[var(--radius-card)] border border-line bg-card-2 text-xl font-semibold">
                          {user.avatar ? (
                            <img className="size-full [image-rendering:pixelated]" src={`data:image/svg+xml,${encodeURIComponent(user.avatar)}`} alt="" width={64} height={64} />
                          ) : Array.from(name)[0]?.toUpperCase()}
                        </div>
                        <div className="min-w-0 break-words">
                          <p className="text-lg font-semibold tracking-[-.02em]">{name}</p>
                          <p className="mt-1 text-sm text-dim">@{user.username}</p>
                        </div>
                      </div>
                      <span className={`inline-flex min-h-8 items-center rounded-full border px-3 text-xs font-semibold ${user.is_public ? "border-cyan/40 bg-cyan/10 text-cyan" : "border-line-2 bg-card-2 text-dim"}`}>
                        {user.is_public ? "Public" : "Private"}
                      </span>
                    </div>
                    <div className="border-t border-line pt-4">
                      {user.is_public ? (
                        <>
                          <p className="text-sm text-dim">Your profile is visible to anyone with its link.</p>
                          {!demo && <a className="mt-3 inline-flex min-h-11 items-center rounded-[var(--radius-control)] border border-line-2 px-3 text-sm font-semibold text-ink underline-offset-4 hover:bg-card-2 hover:underline" href={`/@${encodeURIComponent(user.username)}`}>View public profile <span className="ml-2" aria-hidden="true">↗</span></a>}
                        </>
                      ) : (
                        <p role="status" className="text-sm leading-relaxed text-dim">This profile is private. Change visibility in Edit profile if you want people to find it.</p>
                      )}
                    </div>
                  </section>

                  <dl className="grid content-start gap-3 sm:grid-cols-2 lg:grid-cols-1">
                    <div className="rounded-[var(--radius-card)] border border-line bg-card p-4">
                      <dt className="ui-caption">Username</dt>
                      <dd className="mt-2 break-words font-semibold">@{user.username}</dd>
                    </div>
                    <div className="rounded-[var(--radius-card)] border border-line bg-card p-4">
                      <dt className="ui-caption">Time zone</dt>
                      <dd className="mt-2 break-words font-semibold">{user.timezone}</dd>
                    </div>
                    <div className="rounded-[var(--radius-card)] border border-line bg-card p-4 sm:col-span-2 lg:col-span-1">
                      <dt className="ui-caption">Profile visibility</dt>
                      <dd className="mt-2 font-semibold">{user.is_public ? "Public" : "Private"}</dd>
                    </div>
                  </dl>
                </div>
              </Widget>
            </div>
          );
        }}
      </Gate>
    </Shell>
  );
}
