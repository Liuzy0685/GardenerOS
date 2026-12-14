use alloc::vec::Vec;
use crate::mm::translated_byte_buffer;
use crate::task::current_user_token;

const FD_STDOUT: usize = 1;

pub fn sys_write(fd: usize, buf: *const u8, len: usize) -> isize {
    match fd {
        FD_STDOUT => {
            let buffers = translated_byte_buffer(
                current_user_token(),
                buf,
                len,
            );

            let mut bytes = Vec::with_capacity(len);
            for buffer in buffers {
                bytes.extend_from_slice(buffer);
            }

            print!(
                "{}",
                core::str::from_utf8(&bytes).unwrap()
            );

            len as isize
        }

        _ => {
            panic!("Unsupported fd in sys_write!");
        }
    }
}