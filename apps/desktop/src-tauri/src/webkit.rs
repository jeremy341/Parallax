//! WebKitGTK's DMA-BUF renderer leaves the window blank with NVIDIA's driver and in some virtual machines. Turning it off
//! there costs a little drawing speed. Not yet tried on such a machine.

/// Call before anything starts a thread. A value the person set themselves, including 0, is left alone.
#[cfg(target_os = "linux")]
pub(crate) fn guard_blank_window() {
    const VARIABLE: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    let dmi = |name: &str| {
        std::fs::read_to_string(format!("/sys/class/dmi/id/{name}")).unwrap_or_default()
    };
    let nvidia = std::path::Path::new("/sys/module/nvidia").exists();
    if std::env::var_os(VARIABLE).is_none()
        && affected(nvidia, &dmi("sys_vendor"), &dmi("product_name"))
    {
        std::env::set_var(VARIABLE, "1");
    }
}

fn affected(nvidia: bool, vendor: &str, product: &str) -> bool {
    let virtual_machine = ["QEMU", "VMware", "innotek", "Xen", "Parallels"]
        .iter()
        .any(|name| vendor.contains(name))
        || ["VirtualBox", "VMware", "KVM", "Virtual Machine"]
            .iter()
            .any(|name| product.contains(name));
    nvidia || virtual_machine
}

#[cfg(test)]
mod tests {
    use super::affected;

    #[test]
    fn only_nvidia_and_virtual_machines_are_affected() {
        assert!(affected(true, "LENOVO", "20XW"));
        assert!(affected(
            false,
            "QEMU\n",
            "Standard PC (Q35 + ICH9, 2009)\n"
        ));
        assert!(affected(false, "innotek GmbH\n", "VirtualBox\n"));
        assert!(affected(
            false,
            "Microsoft Corporation\n",
            "Virtual Machine\n"
        ));
        assert!(!affected(
            false,
            "Microsoft Corporation\n",
            "Surface Laptop 5\n"
        ));
        assert!(!affected(false, "Dell Inc.\n", "XPS 13 9310\n"));
        assert!(!affected(false, "", ""));
    }
}
