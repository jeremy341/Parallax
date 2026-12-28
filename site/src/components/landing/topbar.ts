// The floating bar: hidden while the hero is on screen, then it marks the section being read.
const bar = document.querySelector<HTMLElement>("[data-topbar]");
const hero = document.querySelector<HTMLElement>("[data-hero]");

if (bar && hero) {
  new IntersectionObserver(([entry]) => {
    // Gone once only a strip of the hero is left, so the two sets of links are never both on screen.
    bar.toggleAttribute("data-shown", entry.intersectionRatio < 0.15);
  }, { threshold: [0, 0.15] }).observe(hero);

  const links = [...bar.querySelectorAll<HTMLAnchorElement>("[data-section]")];
  const reading = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      for (const link of links) link.toggleAttribute("aria-current", link.dataset.section === entry.target.id);
    }
  }, { rootMargin: "-45% 0px -54% 0px" });
  for (const section of document.querySelectorAll("section[id]")) reading.observe(section);
}

export {};
