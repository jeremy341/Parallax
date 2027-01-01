# Work on another computer

## What is built

A terminal whose own foreground program is `ssh`, `slogin`, `autossh`, `mosh`, `mosh-client` or `et` is a remote shell. It is a `terminal` window (an `agent_terminal` one when its title is an agent's) with **no project**: the local folder says nothing about the server, and it is never `testing`. Shells and `sudo`, `env`, `sshpass` and the like are looked past. An `ssh` started by another program (`git push`, `scp`, `rsync`) changes nothing, and a tunnel (`-N`, `-W`, `-f`) is ignored. Code: `agent/src/classify.rs`, `is_remote_shell`.

Not covered: a remote shell inside an agent's own process tree (the agent wins), and `docker exec` or `kubectl exec`.

## Joining a server's prompt to the laptop's window (design only, not built)

Today a command line prompt typed over SSH earns its words only if the server saw input, which it does not. To credit it, both logs have to show they are the same connection.

**Evidence**

- Server: `SSH_CONNECTION` (client address and port, server address and port) from the environment of the agent process, read while it runs. Agent logs don't record it, so `parallaxd` must run on the server.
- Laptop: the address and port pairs of the TCP connections held by the foreground `ssh` process.
- A match is the same four values on both sides, plus the time rule the spec already uses for other computers (60 s before the window came to the front to 10 minutes after it left).

**What would leave each computer:** one hash of the four values, on the laptop's focus event and the server's prompt event. Never the addresses, ports, host name or user name.

**Why it is not built.** It is a new privacy cost. The hash covers a small space: with a known server, trying every client address and port is practical, so it can reveal where someone connected from. The two computers share no secret to key it with. A random per-connection token (`SetEnv` / `AcceptEnv`) would avoid that, but needs the person to change the server's SSH settings.

**Where it would not join** (it must then earn nothing, as now)

- A NAT between the two changes the client's address or port. Only direct networks (LAN, VPN) would match.
- `ProxyJump` and `ProxyCommand`: the laptop's socket goes to another machine.
- `ControlMaster`: the window's `ssh` has no connection of its own.
- mosh: the SSH connection closes and traffic moves to UDP.
- `tmux` on the server: the environment is from the connection that started the server.

**What a real SSH server test must show**

1. Both sides read the same four values on a direct connection, over IPv4 and IPv6.
2. A NAT, a jump host, `ControlMaster`, mosh and a re-attached `tmux` produce no match, never a wrong one.
3. Two windows to one server match their own prompts only.
4. The process environment and socket table can be read without extra rights on Linux, macOS and Windows.
5. The uploaded events hold no address, port, host or user name.

## One thing for the counting rule

`parallax_1` lets a terminal without a project take one from an earlier or later prompt "there". An event does not say a window is remote, so the rule as written could give an SSH window the project of a local prompt sent from the same terminal. Deciding that needs a marker on the focus event.
