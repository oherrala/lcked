#![allow(unsafe_code)]

use std::ffi::c_void;
use std::io;
use std::sync::OnceLock;

use cfg_if::cfg_if;

static PAGESIZE: OnceLock<usize> = OnceLock::new();

#[inline(always)]
fn sysconf_pagesize() -> usize {
    *PAGESIZE.get_or_init(|| match unsafe { libc::sysconf(libc::_SC_PAGESIZE) } {
        n if n > 0 => n as usize,
        _ => panic!("Couldn't get page size: {}", io::Error::last_os_error()),
    })
}

/// Use
/// [mmap](https://pubs.opengroup.org/onlinepubs/9799919799/functions/mmap.html)
/// to allocate `len` bytes of memory rounded up to next multiple of page size.
///
/// Allocated memory is protected against all accesses. Call [mprotect_read] to
/// open it for reading or [mprotect_write] to open it for writing. Access can
/// be blocked again with [mprotect_none].
///
/// Returns pointer to the beginning of the allocation and length of the
/// allocation.
///
/// Free the allocated memory using [munmap] function.
pub fn mmap_alloc(len: usize) -> io::Result<(*const c_void, usize)> {
    let pagesize = sysconf_pagesize();
    debug_assert!(pagesize > 0, "pagesize must be larger than zero");

    let memlen = if len <= pagesize {
        pagesize
    } else {
        len.div_ceil(pagesize).saturating_mul(pagesize)
    };
    debug_assert!(
        memlen.is_multiple_of(pagesize),
        "requested memory must be multiple of pagesize"
    );

    // For mmap PROT_WRITE (or PROT_READ) is required for mlock(2) syscall to
    // function.
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            memlen,
            libc::PROT_WRITE,
            libc::MAP_ANONYMOUS | libc::MAP_PRIVATE,
            -1,
            0,
        )
    };
    debug_assert!(
        ptr != libc::MAP_FAILED,
        "mmap_allocate failed: {}",
        io::Error::last_os_error()
    );

    if ptr == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }

    Ok((ptr, memlen))
}

/// Free memory allocation made with [mmap_allocate].
pub fn munmap(addr: *mut c_void, len: usize) -> io::Result<()> {
    let ret = unsafe { libc::munmap(addr, len) };
    debug_assert!(ret == 0, "munmap failed: {}", io::Error::last_os_error());
    if ret != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Lock region of memory specified by `addr` and `len` to be resident in memory.
///
/// Some systems might require `addr` to be page aligned.
pub fn mlock(addr: *mut c_void, len: usize) -> io::Result<()> {
    let ret = unsafe { libc::mlock(addr, len) };
    debug_assert!(ret == 0, "mlock failed: {}", io::Error::last_os_error());
    if ret != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Unlock the memory region previously locked with [mlock].
#[allow(dead_code)]
pub fn munlock(addr: *mut c_void, len: usize) -> io::Result<()> {
    let ret = unsafe { libc::munlock(addr, len) };
    debug_assert!(ret == 0, "munlock failed: {}", io::Error::last_os_error());
    if ret != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Protect the memory region specified by `addr` and `len` against all access.
/// To access this memory region for reading call [mprotect_read] first or for
/// write call [mprotect_write].
pub fn mprotect_none(addr: *mut c_void, len: usize) -> io::Result<()> {
    let ret = unsafe { libc::mprotect(addr, len, libc::PROT_NONE) };
    debug_assert!(ret == 0, "mprotect_none failed: {}", io::Error::last_os_error());
    if ret != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Open the memory region specified by `addr` and `len` to be read-only. Memory
/// region can be again protected fully with [mprotect_none].
pub fn mprotect_read(addr: *mut c_void, len: usize) -> io::Result<()> {
    let ret = unsafe { libc::mprotect(addr, len, libc::PROT_READ) };
    debug_assert!(ret == 0, "mprotect_read failed: {}", io::Error::last_os_error());
    if ret != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Open the memory region specified by `addr` and `len` to be write-only. Memory
/// region can be again protected fully with [mprotect_none].
pub fn mprotect_write(addr: *mut c_void, len: usize) -> io::Result<()> {
    let ret = unsafe { libc::mprotect(addr, len, libc::PROT_WRITE) };
    debug_assert!(ret == 0, "mprotect_write failed: {}", io::Error::last_os_error());
    if ret != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Mark the memory region specified by `addr` and `len` to be excluded from
/// core dumps.
///
/// This has effect only on Linux.
pub fn madvice_dontdump(addr: *mut c_void, len: usize) -> io::Result<()> {
    cfg_if! {
        if #[cfg(target_os = "linux")] {
            let ret = unsafe { libc::madvise(addr, len, libc::MADV_DONTDUMP) };
        } else {
            let _silence = (addr, len);
            let ret = 0;
        }
    };
    debug_assert!(ret == 0, "madvice_dontdump failed: {}", io::Error::last_os_error());
    if ret != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Undo previous [madvice_dontdump] for the memory region specified by `addr`
/// and `len`.
///
/// This has effect only on Linux.
#[allow(dead_code)]
pub fn madvice_dodump(addr: *mut c_void, len: usize) -> io::Result<()> {
    cfg_if! {
        if #[cfg(target_os = "linux")] {
            let ret = unsafe { libc::madvise(addr, len, libc::MADV_DODUMP) };
        } else {
            let _silence = (addr, len);
            let ret = 0;
        }
    };
    debug_assert!(ret == 0, "madvice_dodump failed: {}", io::Error::last_os_error());
    if ret != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Mark the memory region specified by `addr` and `len` to be excluded from to
/// be mapped into child process after fork().
///
/// This has effect only on MacOS.
pub fn minherit_none(addr: *mut c_void, len: usize) -> io::Result<()> {
    cfg_if! {
        if #[cfg(target_os = "macos")] {
            let ret = unsafe { libc::minherit(addr, len, libc::VM_INHERIT_NONE) };
        } else {
            let _silence = (addr, len);
            let ret = 0;
        }
    };
    debug_assert!(ret == 0, "minherit_none failed: {}", io::Error::last_os_error());
    if ret != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
