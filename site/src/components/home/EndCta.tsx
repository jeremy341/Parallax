import Logo from "../Logo";
import { REPO, btn, btnQuiet, wrap } from "../ui";

export default function EndCta() {
  return (
    <footer className="border-t border-line pt-[clamp(64px,8vw,104px)] pb-8">
      <div className={wrap}>
        <div className="grid justify-items-center gap-5 text-center">
          <Logo className="w-[72px]" />
          <h2 className="text-[clamp(30px,4vw,52px)] leading-[1.1] font-extrabold tracking-[-.035em] text-balance">Try it on your own hour.</h2>
          <div className="flex flex-wrap justify-center gap-2.5">
            <a className={btn} href="/docs/install/">Install guide</a>
            <a className={btnQuiet} href="/auth/login?next=%2Fapp%2F">Sign in</a>
          </div>
        </div>
        <div className="mt-[clamp(56px,7vw,96px)] flex flex-wrap justify-between gap-x-5 gap-y-2 border-t border-line pt-[22px] text-[13px] text-subtle">
          <span>AGPL-3.0. Not an official Hack Club product.</span>
          <span className="flex gap-4">
            <a className="underline" href="/docs/">Docs</a>
            <a className="underline" href={REPO}>GitHub</a>
            <a className="underline" href="/docs/credits/">Licence</a>
          </span>
        </div>
      </div>
    </footer>
  );
}
