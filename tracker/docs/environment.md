# Virtual machines and remote sessions

Status: built, not deployed. **Not tried in any virtual machine or remote session**: the decision is unit tested with
made-up answers, and the reading of them was only compiled, on Windows.

The tracker writes an `environment` event at start and when it changes (looked at once a minute): `vm` and `remote`,
each a word from a fixed list. Reviewers see what was reported as context on a submission. It is not a check, flags
nothing and changes no counted time. Cloud development machines and work computers reached from home are ordinary.

| System | Virtual machine | Remote session |
| --- | --- | --- |
| Windows | CPUID on x86_64. Hyper-V's host (WSL2, memory integrity) reads as none. ARM: `unknown` | RDP only. VNC and like tools read as `not_seen` |
| Linux | DMI, then CPUID | `XRDP_SESSION`, `VNCDESKTOP`, `SSH_CONNECTION` from the tracker's own environment; otherwise `unknown` |
| macOS | `kern.hv_vmm_present`, the kind not named | not looked for: `unknown` |

It is the computer's own word: a changed tracker or a hypervisor that hides itself says what it likes.
