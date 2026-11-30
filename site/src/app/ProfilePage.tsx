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
                <p className="ui-caption">Your account details and public visibility.</p>
              </header>
              <Widget title="Account" actions={!demo && (
                <a className={buttonClass("quiet")} href="/app/settings/#profile" onClick={navigateWithinApp}>Edit profile</a>
              )}>
                <div className="flex min-w-0 items-center gap-3">
                  <div aria-hidden="true" className="grid size-12 shrink-0 place-items-center overflow-hidden rounded-(--r-card) bg-card-2 text-lg font-semibold">
                    {user.avatar ? (
                      <img className="size-full [image-rendering:pixelated]" src={`data:image/svg+xml,${encodeURIComponent(user.avatar)}`} alt="" width={48} height={48} />
                    ) : Array.from(name)[0]?.toUpperCase()}
                  </div>
                  <div className="min-w-0 break-words">
                    <p className="ui-label">{name}</p>
                    <p className="text-sm text-dim">@{user.username}</p>
                  </div>
                </div>
                <dl className="mt-4 grid gap-3 border-t border-line pt-3 text-sm sm:grid-cols-2">
                  <div className="min-w-0 break-words">
                    <dt className="text-dim">Time zone</dt>
                    <dd>{user.timezone}</dd>
                  </div>
                  <div>
                    <dt className="text-dim">Profile visibility</dt>
                    <dd>{user.is_public ? "Public" : "Private"}</dd>
                  </div>
                </dl>
                {!demo && user.is_public && (
                  <a className="mt-4 inline-block text-sm underline underline-offset-4" href={`/@${encodeURIComponent(user.username)}`}>
                    View public profile
                  </a>
                )}
              </Widget>
            </div>
          );
        }}
      </Gate>
    </Shell>
  );
}
