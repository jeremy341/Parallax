// Small display helpers for public profiles.

/** The name to show for a user: their display name if they set one, otherwise their username. */
export function profileName(user: { display_name?: string | null; username: string }): string {
  return user.display_name ? user.display_name : user.username;
}

/** The public handle for a username, for example "@ada". */
export function profileHandle(username: string): string {
  return `@${username}`;
}
