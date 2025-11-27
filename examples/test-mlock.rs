#![allow(unsafe_code)]

fn main() {
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            4096,
            libc::PROT_NONE,
            libc::MAP_ANONYMOUS | libc::MAP_PRIVATE,
            -1,
            0,
        )
    };

    if ptr == libc::MAP_FAILED {
        println!("mmap failed");
        std::process::exit(1);
    }

    println!("mmap success");

    match unsafe { libc::mlock(ptr, 4096) } {
        0 => println!("mlock success"),
        -1 => println!("mlock failed"),
        n => println!("unknown return value {n}"),
    }
}
