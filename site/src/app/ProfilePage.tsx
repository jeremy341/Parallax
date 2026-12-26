import { Gate, navigateWithinApp, Shell } from "./Shell";
import { isDemo, useLocation, useMe } from "./api";
import { buttonClass } from "./ui/Button";
import { PageHead, PageHero } from "./ui/Hero";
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
              <PageHead title="Your profile" actions={!demo && (
                <a className={buttonClass("quiet") + " min-h-11"} href="/app/settings/#profile" onClick={navigateWithinApp}>Edit profile</a>
              )}>This is how your profile appears.</PageHead>
              <PageHero mark>
                <section aria-label="Profile preview" className="min-w-0">
                  <div aria-hidden="true" className="profile-avatar">
                    {user.avatar ? (
                      <img className="size-full [image-rendering:pixelated]" src={`data:image/svg+xml,${encodeURIComponent(user.avatar)}`} alt="" width={72} height={72} />
                    ) : Array.from(name)[0]?.toUpperCase()}
                  </div>
                  <p className="hero-title mt-5">{name}</p>
                  <p className="hero-line">@{user.username} · {user.is_public ? "Anyone with the link can see your profile." : "Only you can see this. Change it in Edit profile to be found."}</p>
                  <div className="hero-pills">
                    <span className="hero-pill">{user.is_public ? "Public" : "Private"}</span>
                    <span className="hero-pill hero-pill-line">{user.timezone}</span>
                  </div>
                  {user.is_public && !demo && <a className="hero-btn mt-4" href={`/@${encodeURIComponent(user.username)}`}>View public profile <span aria-hidden="true">↗</span></a>}
                </section>
              </PageHero>
            </div>
          );
        }}
      </Gate>
    </Shell>
  );
}
