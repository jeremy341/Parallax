import { Gate, navigateWithinApp, Shell } from "./Shell";
import { isDemo, useLocation, useMe } from "./api";
import { buttonClass } from "./ui/Button";
import { PageHead } from "./ui/calm";
import "./settings-ui.css";
import "./projects/projects.css";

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
              <PageHead title="Your profile" actions={!demo && (
                <a className={buttonClass("quiet") + " min-h-11"} href="/app/settings/#profile" onClick={navigateWithinApp}>Edit profile</a>
              )}>This is how your profile appears.</PageHead>
              <section aria-label="Profile preview" className="ui-widget items-start">
                <div aria-hidden="true" className="profile-avatar">
                  {user.avatar ? (
                    <img className="size-full [image-rendering:pixelated]" src={`data:image/svg+xml,${encodeURIComponent(user.avatar)}`} alt="" width={56} height={56} />
                  ) : Array.from(name)[0]?.toUpperCase()}
                </div>
                <div className="min-w-0">
                  <p className="text-[20px] leading-7 font-semibold tracking-[-.02em] break-words">{name}</p>
                  <p className="text-dim">@{user.username} · {user.is_public ? "Anyone with the link can see your profile." : "Only you can see this. Change it in Edit profile to be found."}</p>
                </div>
                <div className="flex flex-wrap gap-2">
                  <span className="project-detail-badge">{user.is_public ? "Public" : "Private"}</span>
                  <span className="project-detail-badge">{user.timezone}</span>
                </div>
                {user.is_public && !demo && <a className={buttonClass("quiet") + " min-h-11"} href={`/@${encodeURIComponent(user.username)}`}>View public profile <span aria-hidden="true">↗</span></a>}
              </section>
            </div>
          );
        }}
      </Gate>
    </Shell>
  );
}
