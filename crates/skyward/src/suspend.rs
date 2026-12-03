//! Android's system suspend service, which programs of the phone's ask for a
//! wake lock while they talk to hardware that must not sleep in the middle:
//! on Android 17, the library behind `acquire_wake_lock` waits for this
//! service before returning, so NXP's weaver blocks on a credential check
//! until it is served. Each wake lock acquired holds a kernel wake lock of
//! its own until the caller releases it or lets its handle go.

use skyward_binder::parcel::{Parcel, Reader};
use skyward_binder::serve::{Object, Objects};
use skyward_binder::status::{self, Refusal};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

/// The name the service registers under in the service directory.
pub const SERVICE: &str = "android.system.suspend.ISystemSuspend/default";

const SUSPEND: &str = "android.system.suspend.ISystemSuspend";
const WAKELOCK: &str = "android.system.suspend.IWakeLock";
const VERSION: i32 = 1;
const HASH: &str = "082a58c2505b703702f34ab8abcb1d1b5e890be4";

#[cfg(target_os = "android")]
const WAKE_LOCK: &str = "/sys/power/wake_lock";
#[cfg(target_os = "android")]
const WAKE_UNLOCK: &str = "/sys/power/wake_unlock";

/// Where kernel wake locks are taken and given back.
struct KernelLocks {
    lock: PathBuf,
    unlock: PathBuf,
    next: AtomicU64,
}

impl KernelLocks {
    fn new(lock: impl Into<PathBuf>, unlock: impl Into<PathBuf>) -> Arc<Self> {
        Arc::new(Self { lock: lock.into(), unlock: unlock.into(), next: AtomicU64::new(1) })
    }

    fn acquire(self: &Arc<Self>) -> Arc<WakeLock> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let token = format!("skyward-suspend-{id}");
        let _ = std::fs::write(&self.lock, &token);
        Arc::new(WakeLock { unlock: self.unlock.clone(), token, released: AtomicBool::new(false) })
    }
}

struct Suspend<C> {
    objects: Arc<Objects<C>>,
    locks: Arc<KernelLocks>,
}

impl<C: 'static> Object<C> for Suspend<C> {
    fn interface(&self) -> &'static str {
        SUSPEND
    }

    fn version(&self) -> i32 {
        VERSION
    }

    fn hash(&self) -> &'static str {
        HASH
    }

    fn call(&self, _with: &C, code: u32, read: &mut Reader) -> Result<Option<Parcel>, Refusal> {
        const ACQUIRE_WAKE_LOCK: u32 = 1;
        if code != ACQUIRE_WAKE_LOCK {
            return Ok(None);
        }
        let taken = |e: anyhow::Error| Refusal::illegal_argument(format!("{e:#}"));
        let _kind = read.i32().map_err(taken)? as i8;
        let _name = read.opt_string().map_err(taken)?;
        let number = self.objects.lend(self.locks.acquire());
        let mut reply = status::went_through();
        reply.object(number);
        Ok(Some(reply))
    }
}

struct WakeLock {
    unlock: PathBuf,
    token: String,
    released: AtomicBool,
}

impl WakeLock {
    fn release(&self) {
        if !self.released.swap(true, Ordering::SeqCst) {
            let _ = std::fs::write(&self.unlock, &self.token);
        }
    }
}

impl<C> Object<C> for WakeLock {
    fn interface(&self) -> &'static str {
        WAKELOCK
    }

    fn version(&self) -> i32 {
        VERSION
    }

    fn hash(&self) -> &'static str {
        HASH
    }

    fn call(&self, _with: &C, code: u32, _read: &mut Reader) -> Result<Option<Parcel>, Refusal> {
        const RELEASE: u32 = 1;
        if code != RELEASE {
            return Ok(None);
        }
        self.release();
        Ok(Some(status::went_through()))
    }

    fn let_go(&self, _with: &C) {
        self.release();
    }
}

/// Serve `ISystemSuspend/default` for as long as the recovery runs.
#[cfg(target_os = "android")]
pub fn start() -> anyhow::Result<()> {
    use anyhow::Context;
    use skyward_binder::driver::Binder;

    const THREADS: usize = 2;
    let objects: Arc<Objects<Binder>> = Arc::new(Objects::default());
    let binder = Arc::new(Binder::serving(objects.clone()).context("open the driver to serve the suspend service through")?);
    for thread in 0..THREADS {
        let taking = binder.clone();
        std::thread::Builder::new()
            .name(format!("suspend-{thread}"))
            .spawn(move || {
                let Err(e) = taking.serve();
                let _ = skyward_sys::kmsg(&format!("suspend: a thread stopped taking calls: {e:#}"));
            })
            .context("start a thread to take the suspend service's calls")?;
    }
    let locks = KernelLocks::new(WAKE_LOCK, WAKE_UNLOCK);
    let service = objects.keep(Arc::new(Suspend { objects: objects.clone(), locks }));
    skyward_binder::service::add(&binder, SERVICE, service)
}

#[cfg(test)]
mod tests {
    use super::*;
    use skyward_binder::parcel::Payload;
    use skyward_binder::serve::Answer;

    const INTERFACE_VERSION: u32 = 0x00ff_ffff;
    const INTERFACE_HASH: u32 = 0x00ff_fffe;

    fn reply(answer: Answer) -> Parcel {
        match answer {
            Answer::Reply(reply) => reply,
            Answer::Unknown => panic!("the call was not taken"),
        }
    }

    #[test]
    fn acquires_and_releases_wake_locks_over_the_v1_wire_protocol() {
        assert_eq!(SERVICE, "android.system.suspend.ISystemSuspend/default");
        let dir = tempfile::tempdir().unwrap();
        let lock_file = dir.path().join("wake_lock");
        let unlock_file = dir.path().join("wake_unlock");
        let objects = Arc::new(Objects::<()>::default());
        let locks = KernelLocks::new(&lock_file, &unlock_file);
        let svc = objects.keep(Arc::new(Suspend { objects: objects.clone(), locks }));

        let ver = reply(objects.answer(&(), svc, INTERFACE_VERSION, Parcel::call(SUSPEND).bytes()));
        let mut r = Reader::new(ver.bytes());
        status::ok(&mut r).unwrap();
        assert_eq!(r.i32().unwrap(), 1);

        let hash = reply(objects.answer(&(), svc, INTERFACE_HASH, Parcel::call(SUSPEND).bytes()));
        let mut r = Reader::new(hash.bytes());
        status::ok(&mut r).unwrap();
        assert_eq!(r.string().unwrap(), HASH);

        // Method 1: acquireWakeLock(PARTIAL = 0, "weaver")
        let mut call = Parcel::call(SUSPEND);
        call.i32(0);
        call.string("weaver");
        let out = reply(objects.answer(&(), svc, 1, call.bytes()));
        assert_eq!(out.addresses(), [4], "one binder object sits right after the status header");
        let wl_num = u64::from_le_bytes(out.bytes()[12..20].try_into().unwrap());
        assert!(objects.serves(wl_num));
        assert_eq!(std::fs::read_to_string(&lock_file).unwrap(), "skyward-suspend-1");

        // IWakeLock metadata and release()
        let wl_ver = reply(objects.answer(&(), wl_num, INTERFACE_VERSION, Parcel::call(WAKELOCK).bytes()));
        let mut r = Reader::new(wl_ver.bytes());
        status::ok(&mut r).unwrap();
        assert_eq!(r.i32().unwrap(), 1);

        let released = reply(objects.answer(&(), wl_num, 1, Parcel::call(WAKELOCK).bytes()));
        status::ok(&mut Reader::new(released.bytes())).unwrap();
        assert_eq!(std::fs::read_to_string(&unlock_file).unwrap(), "skyward-suspend-1");

        // Dropping the handle afterwards does not write wake_unlock a second time.
        std::fs::write(&unlock_file, "").unwrap();
        objects.let_go(&(), wl_num);
        assert_eq!(std::fs::read_to_string(&unlock_file).unwrap(), "");
    }

    #[test]
    fn dropping_an_unreleased_wake_lock_unlocks_it_and_null_names_are_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let lock_file = dir.path().join("wake_lock");
        let unlock_file = dir.path().join("wake_unlock");
        let objects = Arc::new(Objects::<()>::default());
        let locks = KernelLocks::new(&lock_file, &unlock_file);
        let svc = objects.keep(Arc::new(Suspend { objects: objects.clone(), locks }));

        let mut call = Parcel::call(SUSPEND);
        call.i32(0);
        call.i32(-1);
        let out = reply(objects.answer(&(), svc, 1, call.bytes()));
        let wl_num = u64::from_le_bytes(out.bytes()[12..20].try_into().unwrap());
        assert_eq!(std::fs::read_to_string(&lock_file).unwrap(), "skyward-suspend-1");

        objects.let_go(&(), wl_num);
        assert_eq!(std::fs::read_to_string(&unlock_file).unwrap(), "skyward-suspend-1");
        assert!(matches!(objects.answer(&(), svc, 2, Parcel::call(SUSPEND).bytes()), Answer::Unknown));
    }
}
