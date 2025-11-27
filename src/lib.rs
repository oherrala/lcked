#![allow(unsafe_code)]

use std::io;
use std::ptr::{copy_nonoverlapping, write_volatile};

use libc::c_void;

mod ffi;

pub struct LockedBox {
    /// Pointer to beginning of allocated memory region
    ptr: *const c_void,
    /// Length of the input slice
    len: usize,
    /// Length of allocated memory region
    memlen: usize,
}

impl LockedBox {
    fn new(input: &mut [u8]) -> io::Result<Self> {
        let src_ptr = input.as_ptr();
        let len = input.len();

        let (dst_ptr, memlen) = ffi::mmap_alloc(len)?;
        let _res = ffi::mlock(dst_ptr as *mut c_void, memlen);
        let _res = ffi::madvice_dontdump(dst_ptr as *mut c_void, memlen);
        let _res = ffi::minherit_none(dst_ptr as *mut c_void, len);

        let locked_box = LockedBox {
            ptr: dst_ptr,
            len,
            memlen,
        };

        locked_box.slice_mut_with(|s| {
            unsafe { copy_nonoverlapping(src_ptr, s.as_mut_ptr(), s.len()) };
        })?;

        volatile_zero_with_fence(src_ptr as *mut u8, len);

        Ok(locked_box)
    }

    pub fn clear(&self) {
        let _ret = self.slice_mut_with(|s| volatile_zero_with_fence(s.as_mut_ptr(), s.len()));
    }

    pub fn slice_mut_with<F, T>(&self, f: F) -> io::Result<T>
    where
        F: FnOnce(&mut [u8]) -> T,
    {
        let slice: &mut [u8] =
            unsafe { std::slice::from_raw_parts_mut(self.ptr as *mut u8, self.len) };
        ffi::mprotect_write(self.ptr as *mut c_void, self.memlen)?;
        let ret: T = f(slice);
        ffi::mprotect_none(self.ptr as *mut c_void, self.memlen)?;
        Ok(ret)
    }

    pub fn slice_with<F, T>(&self, f: F) -> io::Result<T>
    where
        F: FnOnce(&[u8]) -> T,
    {
        let slice: &[u8] = unsafe { std::slice::from_raw_parts(self.ptr as *const u8, self.len) };
        ffi::mprotect_read(self.ptr as *mut c_void, self.memlen)?;
        let ret: T = f(slice);
        ffi::mprotect_none(self.ptr as *mut c_void, self.memlen)?;
        Ok(ret)
    }

    pub fn addr_range(&self) -> (usize, usize) {
        (self.ptr as usize, unsafe { self.ptr.add(self.memlen) }
            as usize)
    }
}

impl Drop for LockedBox {
    fn drop(&mut self) {
        self.clear();
        let _res = ffi::munmap(self.ptr as *mut c_void, self.memlen);
    }
}

impl TryFrom<String> for LockedBox {
    type Error = io::Error;

    fn try_from(mut value: String) -> Result<Self, Self::Error> {
        LockedBox::new(unsafe { value.as_bytes_mut() })
    }
}

impl TryFrom<Vec<u8>> for LockedBox {
    type Error = io::Error;

    fn try_from(mut value: Vec<u8>) -> Result<Self, Self::Error> {
        LockedBox::new(&mut value)
    }
}

impl TryFrom<Box<[u8]>> for LockedBox {
    type Error = io::Error;

    fn try_from(mut value: Box<[u8]>) -> Result<Self, Self::Error> {
        LockedBox::new(&mut value)
    }
}

fn volatile_zero_with_fence(ptr: *mut u8, len: usize) {
    for i in 0..len {
        unsafe {
            write_volatile(ptr.add(i), 0u8);
        }
    }
    std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use crate::LockedBox;

    quickcheck::quickcheck! {
        fn prop_locked_box_slice_with_string(xs: String) -> bool {
            let xs2 = xs.clone();
            let loota = LockedBox::try_from(xs2).unwrap();
            loota.slice_with(|s| &xs == std::str::from_utf8(s).unwrap()).unwrap()
        }
    }
}
