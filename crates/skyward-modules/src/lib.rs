use anyhow::{anyhow, bail, Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

pub mod modprobe;

/// Where a module source's files are in the recovery: the vendor_boot
/// ramdisk's modules under /lib/modules, the vendor_dlkm and vendor
/// partitions where they are mounted, and the kernel's own modules in
/// system_dlkm, which newer kernels flatten into one folder and 6.1 GKI
/// kernels keep under the kernel release's folder in lib/modules.
pub fn source_dir(source: &str) -> Result<PathBuf> {
    Ok(match source {
        "vendor_boot" => PathBuf::from("/lib/modules"),
        "vendor_dlkm" => PathBuf::from("/vendor_dlkm/lib/modules"),
        "vendor" => PathBuf::from("/vendor/lib/modules"),
        "system_dlkm" => system_dlkm_dir(
            &[Path::new("/system_dlkm"), Path::new("/mnt/system_dlkm")],
            fs::read_to_string("/proc/sys/kernel/osrelease").ok().as_deref().map(str::trim),
            kernel_page_size(),
        ),
        _ => bail!("unknown module source {source:?}"),
    })
}

fn kernel_page_size() -> u64 {
    #[cfg(unix)]
    {
        u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or(4096)
    }
    #[cfg(not(unix))]
    {
        4096
    }
}

/// Locate the module folder inside `system_dlkm`, whether flattened under
/// `flatten/lib/modules` or kept under `lib/modules/<release>`.
fn system_dlkm_dir(roots: &[&Path], release: Option<&str>, page_size: u64) -> PathBuf {
    for root in roots {
        let flat = root.join("flatten/lib/modules");
        if flat.is_dir() {
            return flat;
        }
        let modules = root.join("lib/modules");
        if !modules.is_dir() {
            continue;
        }
        if modules.join("modules.dep").is_file() {
            return modules;
        }
        let mut names: Vec<String> = fs::read_dir(&modules)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        if let Some(rel) = release
            && let Ok(matched) = modprobe::version_dirs(&names, rel, page_size)
            && let Some(dir) = matched.into_iter().map(|n| modules.join(n)).find(|d| d.join("modules.dep").is_file())
        {
            return dir;
        }
        names.sort();
        if let Some(dir) = names.into_iter().map(|n| modules.join(n)).find(|d| d.join("modules.dep").is_file()) {
            return dir;
        }
    }
    PathBuf::from("/system_dlkm/flatten/lib/modules")
}

/// Load `names` (module names without `.ko`) with their dependencies. Each
/// comes from the first of `dirs` that holds it, directly or in a nested
/// kernel subtree, and its dependencies from that directory's modules.dep;
/// a module the kernel already has counts as loaded. Returns the files
/// loaded, dependencies first.
pub fn load(dirs: &[PathBuf], names: &[String]) -> Result<Vec<PathBuf>> {
    let mut loaded = Vec::new();
    for name in names {
        let file = format!("{name}.ko");
        let dir = dirs
            .iter()
            .find(|d| d.join(&file).is_file() || find_file(d, &file).is_some())
            .ok_or_else(|| anyhow!("{file} is in none of {dirs:?}"))?;
        let graph = parse_dep(dir)?;
        for m in graph.load_order(std::slice::from_ref(&file)) {
            let path = graph
                .resolve_path(&m)
                .ok_or_else(|| anyhow!("{m} is listed in {}/modules.dep but missing", dir.display()))?;
            insmod(&path, "")?;
            loaded.push(path);
        }
    }
    Ok(loaded)
}

/// A `modules.dep` graph: each module file mapped to the module files it
/// depends on. Keys and values are reduced to bare file names so the graph is
/// independent of where the modules were sourced from (GKI devices keep them
/// in several places: vendor_boot ramdisk, vendor_dlkm, vendor).
#[derive(Debug, Default)]
pub struct ModuleGraph {
    pub base: PathBuf,
    pub deps: BTreeMap<String, Vec<String>>,
}

pub fn parse_dep(base: impl AsRef<Path>) -> Result<ModuleGraph> {
    let base = base.as_ref().to_path_buf();
    let dep_path = base.join("modules.dep");
    let text = fs::read_to_string(&dep_path)
        .with_context(|| format!("read {}", dep_path.display()))?;
    let mut deps = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((lhs, rhs)) = line.split_once(':') else {
            continue;
        };
        let name = basename(lhs.trim());
        let ds = rhs.split_whitespace().map(basename).collect();
        deps.insert(name, ds);
    }
    Ok(ModuleGraph { base, deps })
}

fn basename(p: &str) -> String {
    Path::new(p)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.to_string())
}

impl ModuleGraph {
    /// Topologically ordered load list. With an empty `requested`, every module
    /// in the graph is scheduled; otherwise only the requested modules and
    /// their transitive dependencies, dependencies first.
    pub fn load_order(&self, requested: &[String]) -> Vec<String> {
        let mut order = Vec::new();
        let mut seen = BTreeSet::new();
        let list: Vec<String> = if requested.is_empty() {
            self.deps.keys().cloned().collect()
        } else {
            requested.to_vec()
        };
        for m in list {
            self.visit(&m, &mut seen, &mut order);
        }
        order
    }

    fn visit(&self, m: &str, seen: &mut BTreeSet<String>, order: &mut Vec<String>) {
        if !seen.insert(m.to_string()) {
            return;
        }
        if let Some(ds) = self.deps.get(m) {
            for d in ds {
                self.visit(d, seen, order);
            }
        }
        order.push(m.to_string());
    }

    pub fn resolve_path(&self, module: &str) -> Option<PathBuf> {
        let direct = self.base.join(module);
        if direct.exists() {
            return Some(direct);
        }
        find_file(&self.base, module)
    }
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name) {
                return Some(f);
            }
        } else if p.file_name().map(|s| s == name).unwrap_or(false) {
            return Some(p);
        }
    }
    None
}

/// Hand the open module `file` to the kernel with the settings `params`.
#[cfg(target_os = "android")]
fn finit_module(file: &fs::File, params: &str) -> std::io::Result<()> {
    use std::os::unix::io::AsRawFd;
    let params = std::ffi::CString::new(params).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let rc = unsafe { libc::syscall(libc::SYS_finit_module, file.as_raw_fd(), params.as_ptr(), 0 as libc::c_int) };
    if rc != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(target_os = "android"))]
fn finit_module(_file: &fs::File, _params: &str) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "modules are loaded only on the phone"))
}

/// Hand an in-memory module image to the kernel with `SYS_init_module`.
/// Used when SELinux denies `module_load` on `system_dlkm_file` for
/// `finit_module`, matching how Android's `toybox insmod` falls back.
#[cfg(target_os = "android")]
fn init_module(bytes: &[u8], params: &str) -> std::io::Result<()> {
    let params = std::ffi::CString::new(params).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let rc = unsafe {
        libc::syscall(
            libc::SYS_init_module,
            bytes.as_ptr(),
            bytes.len() as libc::c_ulong,
            params.as_ptr(),
        )
    };
    if rc != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(target_os = "android"))]
fn init_module(_bytes: &[u8], _params: &str) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "modules are loaded only on the phone"))
}

/// Load an opened `.ko` file into the kernel, falling back when SELinux
/// denies `finit_module` on labels such as `system_dlkm_file`: first via
/// `init_module` from userspace memory, and if that is also denied or the
/// module requires file-based loading, via a temporary copy on `rootfs`
/// (`/skyward/run`).
pub(crate) fn load_file(file: &fs::File, params: &str) -> std::io::Result<()> {
    load_file_with(
        file,
        Path::new("/skyward/run"),
        |f| finit_module(f, params),
        |bytes| init_module(bytes, params),
    )
}

fn load_file_with(
    file: &fs::File,
    stage_dir: &Path,
    mut try_finit: impl FnMut(&fs::File) -> std::io::Result<()>,
    mut try_init: impl FnMut(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::{Read, Seek, SeekFrom};

    let first_err = match try_finit(file) {
        Ok(()) => return Ok(()),
        Err(e) if e.raw_os_error() == Some(libc::EACCES) => e,
        Err(e) => return Err(e),
    };

    let mut bytes = Vec::new();
    let mut reader = file;
    reader.seek(SeekFrom::Start(0))?;
    reader.read_to_end(&mut bytes)?;

    let init_err = match try_init(&bytes) {
        Ok(()) => return Ok(()),
        Err(e) if matches!(e.raw_os_error(), Some(libc::EACCES | libc::ENOEXEC)) => e,
        Err(e) => return Err(e),
    };

    if fs::create_dir_all(stage_dir).is_err() {
        return Err(first_err);
    }
    let staged = stage_dir.join(format!(".skyward-mod-{}.ko", std::process::id()));
    if fs::write(&staged, &bytes).is_err() {
        let _ = fs::remove_file(&staged);
        return Err(init_err);
    }
    let res = fs::File::open(&staged).and_then(|f| try_finit(&f));
    let _ = fs::remove_file(&staged);
    res
}

pub fn insmod(path: impl AsRef<Path>, params: &str) -> Result<()> {
    let path = path.as_ref();
    let f = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    match load_file(&f, params) {
        Ok(()) => Ok(()),
        // Already loaded is success for our purposes.
        Err(e) if e.raw_os_error() == Some(libc::EEXIST) => Ok(()),
        Err(e) => Err(e).with_context(|| format!("load_module {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_dependencies_first() {
        let mut deps = BTreeMap::new();
        deps.insert("a.ko".to_string(), vec!["b.ko".to_string()]);
        deps.insert("b.ko".to_string(), vec!["c.ko".to_string()]);
        deps.insert("c.ko".to_string(), vec![]);
        let g = ModuleGraph { base: PathBuf::new(), deps };
        let order = g.load_order(&["a.ko".to_string()]);
        assert_eq!(order, vec!["c.ko", "b.ko", "a.ko"]);
    }

    #[test]
    fn strips_paths_to_basenames() {
        assert_eq!(basename("kernel/drivers/foo/bar.ko"), "bar.ko");
    }

    #[test]
    fn finds_system_dlkm_whether_flattened_or_versioned_with_nested_modules() {
        let tmp = tempfile::tempdir().unwrap();
        let flat_root = tmp.path().join("flat");
        let flat_dir = flat_root.join("flatten/lib/modules");
        fs::create_dir_all(&flat_dir).unwrap();
        assert_eq!(system_dlkm_dir(&[&flat_root], Some("6.12.0-android16"), 4096), flat_dir);

        let ver_root = tmp.path().join("ver");
        let rel = "6.1.75-android14-11-gki";
        let ver_dir = ver_root.join("lib/modules").join(rel);
        let rfkill_dir = ver_dir.join("kernel/net/rfkill");
        fs::create_dir_all(&rfkill_dir).unwrap();
        fs::write(ver_dir.join("modules.dep"), "kernel/net/rfkill/rfkill.ko:\n").unwrap();
        fs::write(rfkill_dir.join("rfkill.ko"), b"").unwrap();
        assert_eq!(system_dlkm_dir(&[&ver_root], Some(rel), 4096), ver_dir);
        assert!(find_file(&ver_dir, "rfkill.ko").is_some());
        let g = parse_dep(&ver_dir).unwrap();
        assert_eq!(g.resolve_path("rfkill.ko").unwrap(), rfkill_dir.join("rfkill.ko"));
    }

    #[test]
    fn falls_back_from_selinux_denied_finit_to_init_module_and_rootfs_staging() {
        let tmp = tempfile::tempdir().unwrap();
        let ko = tmp.path().join("rfkill.ko");
        let stage = tmp.path().join("run");
        fs::write(&ko, b"\x7fELF-fake-rfkill").unwrap();

        // 1. finit_module denied by SELinux (EACCES) -> init_module succeeds in memory.
        let file = fs::File::open(&ko).unwrap();
        let mut seen_bytes = Vec::new();
        load_file_with(
            &file,
            &stage,
            |_| Err(std::io::Error::from_raw_os_error(libc::EACCES)),
            |bytes| {
                seen_bytes.extend_from_slice(bytes);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(seen_bytes, b"\x7fELF-fake-rfkill");
        assert!(!stage.exists(), "in-memory init_module needs no staged file");

        // 2. Both direct finit_module and init_module denied -> staged on rootfs succeeds and cleans up.
        let file = fs::File::open(&ko).unwrap();
        let mut finit_calls = 0usize;
        load_file_with(
            &file,
            &stage,
            |f| {
                finit_calls += 1;
                if finit_calls == 1 {
                    Err(std::io::Error::from_raw_os_error(libc::EACCES))
                } else {
                    assert_eq!(f.metadata().unwrap().len(), b"\x7fELF-fake-rfkill".len() as u64);
                    Ok(())
                }
            },
            |_| Err(std::io::Error::from_raw_os_error(libc::EACCES)),
        )
        .unwrap();
        assert_eq!(finit_calls, 2);
        assert_eq!(fs::read_dir(&stage).unwrap().count(), 0, "staged module copy is unlinked");

        // 3. EEXIST from init_module is preserved for callers.
        let file = fs::File::open(&ko).unwrap();
        let err = load_file_with(
            &file,
            &stage,
            |_| Err(std::io::Error::from_raw_os_error(libc::EACCES)),
            |_| Err(std::io::Error::from_raw_os_error(libc::EEXIST)),
        )
        .unwrap_err();
        assert_eq!(err.raw_os_error(), Some(libc::EEXIST));
    }
}
