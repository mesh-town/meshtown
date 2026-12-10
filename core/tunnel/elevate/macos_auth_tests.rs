use std::io::Write;
use std::os::fd::FromRawFd;

use super::{read_all, OUTPUT_LIMIT};

/// A pipe as `FILE`: the read end for `read_all`, the write end as a file for the writer thread.
fn pipe() -> (*mut libc::FILE, std::fs::File) {
    let mut fds = [0; 2];
    // SAFETY: `fds` has room for the two ends.
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
    // SAFETY: `fds[0]` is an open read end; the mode is a valid C string.
    let read = unsafe { libc::fdopen(fds[0], c"r".as_ptr()) };
    assert!(!read.is_null());
    // SAFETY: `fds[1]` is an open write end, and only this file owns it.
    let write = unsafe { std::fs::File::from_raw_fd(fds[1]) };
    (read, write)
}

#[test]
fn read_all_keeps_the_tail() {
    let (read, mut write) = pipe();
    let writer = std::thread::spawn(move || {
        write.write_all(&vec![b'x'; 70 * 1024]).unwrap();
        write.write_all(b"exit 0\n").unwrap();
    });
    let out = read_all(read);
    writer.join().unwrap();
    assert_eq!(out.len(), OUTPUT_LIMIT);
    assert!(out.starts_with('x'));
    assert!(out.ends_with("xexit 0\n"));
}

#[test]
fn read_all_keeps_short_output_whole() {
    let (read, mut write) = pipe();
    write.write_all(b"done\nexit 0\n").unwrap();
    drop(write);
    assert_eq!(read_all(read), "done\nexit 0\n");
}
