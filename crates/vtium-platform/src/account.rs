//! Accounts through the name service: an account's passwd entry by its
//! name or its user id, and its groups.
//!
//! Two parts of vtium look accounts up. The image helper's host finds the
//! account each helper runs as (`image_helper`), and vtium's root process
//! under the privilege split finds the account `vtium` that the drawing
//! process runs as, with its home folder. Each lookup goes through the C
//! library's reentrant calls, `getpwnam_r(3)`, `getpwuid_r(3)` and
//! `getgrouplist(3)`, so it reads `/etc/passwd`, `/etc/group` and any
//! other source that nsswitch.conf names.

use std::ffi::{CStr, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

/// An account's passwd entry: its user id, its primary group id, its name
/// and its home folder. The C library may leave the name or the home
/// folder out, and each is `None` then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub uid: u32,
    pub gid: u32,
    pub name: Option<Vec<u8>>,
    pub home: Option<PathBuf>,
}

/// The passwd entry of the account `name`, through `getpwnam_r(3)`, or
/// `None` when no account has that name.
pub fn by_name(name: &CStr) -> Option<Entry> {
    passwd(|pw, buf, res| {
        #[expect(
            unsafe_code,
            reason = "getpwnam_r(3), the name service's account lookup"
        )]
        // SAFETY: every pointer is a live local or the caller's buffer of
        // the length given; the answer points into that buffer, which
        // `passwd` reads only while the buffer lives.
        unsafe {
            libc::getpwnam_r(name.as_ptr(), pw, buf.as_mut_ptr(), buf.len(), res)
        }
    })
}

/// The passwd entry of the account whose user id is `uid`, through
/// `getpwuid_r(3)`, or `None` when no account has that user id.
pub fn by_uid(uid: u32) -> Option<Entry> {
    passwd(|pw, buf, res| {
        #[expect(
            unsafe_code,
            reason = "getpwuid_r(3), the name service's account lookup"
        )]
        // SAFETY: as in `by_name`.
        unsafe {
            libc::getpwuid_r(uid, pw, buf.as_mut_ptr(), buf.len(), res)
        }
    })
}

/// The groups of the account `name`, its primary group `gid` among them,
/// through `getgrouplist(3)`, sorted and each once.
pub fn groups(name: &CStr, gid: u32) -> Option<Vec<u32>> {
    let mut n: libc::c_int = 32;
    loop {
        let mut list = vec![0 as libc::gid_t; usize::try_from(n).ok()?];
        let mut got = n;
        #[expect(
            unsafe_code,
            reason = "getgrouplist(3), the name service's group lookup"
        )]
        // SAFETY: `list` holds `got` gids, which getgrouplist writes at
        // most, and it writes the count it needs through `got`.
        let r = unsafe { libc::getgrouplist(name.as_ptr(), gid, list.as_mut_ptr(), &mut got) };
        if r >= 0 {
            list.truncate(usize::try_from(got).ok()?);
            list.sort_unstable();
            list.dedup();
            return Some(list);
        }
        if got <= n || got > 65_536 {
            return None;
        }
        n = got;
    }
}

/// One `passwd` lookup through `call`, its buffer grown until the entry
/// fits.
fn passwd(
    call: impl Fn(*mut libc::passwd, &mut Vec<libc::c_char>, *mut *mut libc::passwd) -> libc::c_int,
) -> Option<Entry> {
    let mut size = 16_384usize;
    loop {
        let mut buf: Vec<libc::c_char> = vec![0; size];
        #[expect(unsafe_code, reason = "a zeroed passwd, which getpw*_r fills")]
        // SAFETY: `passwd` is plain old data, for which all zeroes is a
        // valid value of every field.
        let mut pw: libc::passwd = unsafe { std::mem::zeroed() };
        let mut res: *mut libc::passwd = std::ptr::null_mut();
        let r = call(&mut pw, &mut buf, &mut res);
        if r == libc::ERANGE && size < 1 << 22 {
            size = size.saturating_mul(2);
            continue;
        }
        if r != 0 || res.is_null() {
            return None;
        }
        let name = (!pw.pw_name.is_null()).then(|| {
            #[expect(unsafe_code, reason = "the name getpw*_r wrote into the buffer")]
            // SAFETY: on success pw_name points at a NUL-terminated string
            // in `buf`, which lives to the end of this function.
            unsafe { CStr::from_ptr(pw.pw_name) }.to_bytes().to_vec()
        });
        let home = (!pw.pw_dir.is_null()).then(|| {
            #[expect(unsafe_code, reason = "the home folder getpw*_r wrote into the buffer")]
            // SAFETY: on success pw_dir points at a NUL-terminated string
            // in `buf`, which lives to the end of this function.
            let dir = unsafe { CStr::from_ptr(pw.pw_dir) };
            PathBuf::from(OsStr::from_bytes(dir.to_bytes()))
        });
        return Some(Entry {
            uid: pw.pw_uid,
            gid: pw.pw_gid,
            name,
            home,
        });
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    /// Root's entry is found by its name and by its user id, with its own
    /// group among its groups, and no account answers a name nobody uses.
    #[test]
    fn root_is_found_by_name_and_by_uid_with_its_groups() {
        let by_name = by_name(c"root").unwrap();
        assert_eq!((by_name.uid, by_name.gid), (0, 0));
        assert_eq!(by_name.name.as_deref(), Some(&b"root"[..]));
        let by_uid = by_uid(0).unwrap();
        assert_eq!((by_uid.uid, by_uid.gid), (0, 0));
        let groups = groups(c"root", 0).unwrap();
        assert!(groups.contains(&0));
        assert!(
            groups.windows(2).all(|w| w.first() < w.last()),
            "{groups:?}"
        );
        assert_eq!(super::by_name(c"vtium-no-such-account"), None);
    }
}
