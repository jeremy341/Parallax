// The server's rules for return addresses, said before sending, and the link a program sends people to.
const MOST_ADDRESSES = 5;
export const MOST_WEBHOOKS = 3;

const LOCAL = ["localhost", "127.0.0.1", "[::1]"];

export function addressProblem(address: string): string | null {
  let url: URL;
  try {
    url = new URL(address);
  } catch {
    return "not a web address";
  }
  if (url.search || url.hash || address.includes("?") || address.includes("#")) return "leave out ? and #";
  if (url.protocol === "http:") return LOCAL.includes(url.hostname) ? null : "use https (http only for localhost)";
  if (url.protocol !== "https:") return "use https";
  return url.hostname.includes(".") ? null : "use a domain name";
}

export function addressesProblem(addresses: string[]): string | null {
  if (addresses.length > MOST_ADDRESSES) return "At most five addresses.";
  for (const address of addresses) {
    const why = addressProblem(address);
    if (why) return `${address}: ${why}.`;
  }
  return null;
}

/** The names the server fills into a submit form's address. */
export const FORM_NAMES = ["hours", "review_url", "submission_id", "project", "title", "repo_url", "demo_url", "description", "username"];

export function formProblem(address: string): string | null {
  if (!address) return null;
  let url: URL;
  try {
    url = new URL(address);
  } catch {
    return "That is not a web address.";
  }
  if (address.includes("#")) return "Remove the # part of the address.";
  if (url.protocol === "http:" ? !LOCAL.includes(url.hostname) : url.protocol !== "https:") return "Use https (http only for localhost).";
  if (url.protocol === "https:" && !url.hostname.includes(".")) return "Use a domain name.";
  const [base, ...rest] = address.split("?");
  if (/[{}]/.test(base)) return "Put names like {hours} only after the ? in the address.";
  const left = rest.join("?").replace(new RegExp(`\\{(${FORM_NAMES.join("|")})\\}`, "g"), "");
  return /[{}]/.test(left) ? `Only these can be filled in: ${FORM_NAMES.map((n) => `{${n}}`).join(", ")}.` : null;
}

export const authorizeLink = (origin: string, clientId: string, address?: string) =>
  `${origin}/oauth/authorize?client_id=${encodeURIComponent(clientId)}&redirect_uri=${encodeURIComponent(address ?? "https://your-program.example/callback")}&response_type=code&scope=profile+read+review&state=RANDOM`;
