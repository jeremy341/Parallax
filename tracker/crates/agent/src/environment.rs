//! Whether this computer is a virtual machine and whether it is being used over a remote connection: two words from a
//! short list, nothing else about the machine. Where that can't be told it says so.

use parallax_core::event::{Remote, Vm};

/// What the processor says of itself. `root` is Hyper-V's own host: a real PC with Hyper-V, WSL2 or memory integrity
/// switched on also runs on the hypervisor.
#[derive(Debug, Clone, Default)]
pub struct Cpu {
    pub hypervisor: bool,
    pub vendor: String,
    pub root: bool,
}

/// What the firmware calls the machine.
#[derive(Debug, Clone, Default)]
pub struct Dmi {
    pub vendor: String,
    pub product: String,
}

fn from_dmi(d: &Dmi) -> Option<Vm> {
    let (vendor, product) = (d.vendor.to_lowercase(), d.product.to_lowercase());
    let either = |word: &str| vendor.contains(word) || product.contains(word);
    Some(if either("vmware") {
        Vm::Vmware
    } else if either("virtualbox") || vendor.contains("innotek") {
        Vm::Virtualbox
    } else if either("parallels") {
        Vm::Parallels
    } else if either("qemu") {
        Vm::Qemu
    } else if either("kvm") {
        Vm::Kvm
    } else if vendor.contains("xen") || product.contains("hvm domu") {
        Vm::Xen
    } else if vendor.contains("microsoft") && product == "virtual machine" {
        Vm::Hyperv
    } else if product.contains("virtualmac") {
        Vm::Apple
    } else {
        return None;
    })
}

pub fn vm(cpu: Option<&Cpu>, dmi: Option<&Dmi>) -> Vm {
    if let Some(named) = dmi.and_then(from_dmi) {
        return named;
    }
    match cpu {
        Some(c) if c.hypervisor => match c.vendor.trim_matches(['\0', ' ']) {
            "Microsoft Hv" if c.root => Vm::None,
            "Microsoft Hv" => Vm::Hyperv,
            "VMwareVMware" => Vm::Vmware,
            "VBoxVBoxVBox" => Vm::Virtualbox,
            "KVMKVMKVM" => Vm::Kvm,
            "XenVMMXenVMM" => Vm::Xen,
            "prl hyperv" | "lrpepyh  vr" => Vm::Parallels,
            "TCGTCGTCGTCG" => Vm::Qemu,
            _ => Vm::Other,
        },
        Some(_) => Vm::None,
        // Firmware that names a real maker, and no word from the processor.
        None if dmi.is_some() => Vm::None,
        None => Vm::Unknown,
    }
}

/// From the variables a Linux session carries. A service started apart from the session may carry none, so their
/// absence says nothing.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn remote_from_env(get: impl Fn(&str) -> Option<String>) -> Remote {
    let set = |k: &str| get(k).is_some_and(|v| !v.is_empty());
    if set("XRDP_SESSION") {
        Remote::Rdp
    } else if set("VNCDESKTOP") {
        Remote::Vnc
    } else if set("SSH_CONNECTION") || set("SSH_TTY") {
        Remote::Ssh
    } else {
        Remote::Unknown
    }
}

#[cfg(target_arch = "x86_64")]
fn cpu() -> Option<Cpu> {
    use std::arch::x86_64::__cpuid;
    // Every x86_64 processor has CPUID; leaves above the reported maximum are not read.
    #[allow(unused_unsafe)]
    let leaf = |n: u32| unsafe { __cpuid(n) };
    if leaf(1).ecx & (1 << 31) == 0 {
        return Some(Cpu::default());
    }
    let top = leaf(0x4000_0000);
    let vendor: Vec<u8> = [top.ebx, top.ecx, top.edx].iter().flat_map(|r| r.to_le_bytes()).collect();
    let vendor = String::from_utf8_lossy(&vendor).into_owned();
    // CreatePartitions, which only the partition that runs the others holds.
    let root = vendor == "Microsoft Hv" && top.eax >= 0x4000_0003 && leaf(0x4000_0003).ebx & 1 != 0;
    Some(Cpu { hypervisor: true, vendor, root })
}

#[cfg(not(target_arch = "x86_64"))]
fn cpu() -> Option<Cpu> {
    None
}

#[cfg(windows)]
pub fn look() -> (Vm, Remote) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};
    // VNC and its like show the console itself, which Windows does not call a remote session.
    let remote = if unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0 { Remote::Rdp } else { Remote::NotSeen };
    (vm(cpu().as_ref(), None), remote)
}

#[cfg(target_os = "linux")]
pub fn look() -> (Vm, Remote) {
    let read = |name: &str| std::fs::read_to_string(format!("/sys/class/dmi/id/{name}")).map(|s| s.trim().to_string());
    let dmi = read("sys_vendor").ok().map(|vendor| Dmi { vendor, product: read("product_name").unwrap_or_default() });
    (vm(cpu().as_ref(), dmi.as_ref()), remote_from_env(|k| std::env::var(k).ok()))
}

#[cfg(target_os = "macos")]
pub fn look() -> (Vm, Remote) {
    let guest = std::process::Command::new("/usr/sbin/sysctl").args(["-n", "kern.hv_vmm_present"]).output().ok();
    let vm = match guest.filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()) {
        Some(v) if v == "1" => Vm::Other,
        Some(v) if v == "0" => Vm::None,
        _ => Vm::Unknown,
    };
    // Screen sharing is not looked for.
    (vm, Remote::Unknown)
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn look() -> (Vm, Remote) {
    (Vm::Unknown, Remote::Unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu_of(vendor: &str, root: bool) -> Cpu {
        Cpu { hypervisor: true, vendor: vendor.into(), root }
    }

    fn dmi(vendor: &str, product: &str) -> Dmi {
        Dmi { vendor: vendor.into(), product: product.into() }
    }

    #[test]
    fn a_pc_that_runs_hyper_v_is_not_a_virtual_machine() {
        assert_eq!(vm(Some(&cpu_of("Microsoft Hv", true)), None), Vm::None);
        assert_eq!(vm(Some(&cpu_of("Microsoft Hv", true)), Some(&dmi("Microsoft Corporation", "Surface Laptop 5"))), Vm::None);
        assert_eq!(vm(Some(&cpu_of("Microsoft Hv", false)), None), Vm::Hyperv);
    }

    #[test]
    fn guests_are_named_by_firmware_or_processor() {
        assert_eq!(vm(Some(&cpu_of("VMwareVMware", false)), None), Vm::Vmware);
        assert_eq!(vm(Some(&cpu_of("KVMKVMKVM\0\0\0", false)), None), Vm::Kvm);
        assert_eq!(vm(Some(&cpu_of("Microsoft Hv", false)), Some(&dmi("QEMU", "Standard PC"))), Vm::Qemu);
        assert_eq!(vm(None, Some(&dmi("innotek GmbH", "VirtualBox"))), Vm::Virtualbox);
        assert_eq!(vm(Some(&cpu_of("something new", false)), None), Vm::Other);
        assert_eq!(vm(Some(&Cpu::default()), Some(&dmi("LENOVO", "20XW"))), Vm::None);
        assert_eq!(vm(None, Some(&dmi("Raspberry Pi", "5"))), Vm::None);
        assert_eq!(vm(None, None), Vm::Unknown);
    }

    #[test]
    fn a_remote_session_is_told_from_the_environment_or_left_unknown() {
        let with = |k: &'static str| remote_from_env(move |name| (name == k).then(|| "x".to_string()));
        assert_eq!(with("XRDP_SESSION"), Remote::Rdp);
        assert_eq!(with("VNCDESKTOP"), Remote::Vnc);
        assert_eq!(with("SSH_CONNECTION"), Remote::Ssh);
        assert_eq!(with("HOME"), Remote::Unknown);
    }
}
